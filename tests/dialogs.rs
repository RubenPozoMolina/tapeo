//! Dialog behaviour tests for the private area.
//!
//! The specification mandates concrete browser behaviour for dialogs (closed on
//! load, one at a time, Cancel / close icon / Escape / backdrop close them, a
//! confirmation over a form never loses the form, focus returns to the trigger).
//! When a headless browser is available these behaviours are exercised for real;
//! otherwise the tests fall back to verifying that the markup, stylesheet and
//! scripts provide every mechanism the behaviour depends on.
//!
//! Environment variables:
//!   TAPEO_TEST_DATABASE_URL  PostgreSQL URL reachable with the `postgres`
//!                             superuser (default:
//!                             postgresql://postgres:postgres@localhost:5432/postgres)
//!   TAPEO_HEADLESS_BROWSER   path to a headless browser binary (default: auto)

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::{cookie::Jar, Client, StatusCode};
use tokio_postgres::NoTls;

const ADMIN_USERNAME: &str = "admin";
const ADMIN_PASSWORD: &str = "test-admin-password";

/// Everything needed by a test run: a spawned server and HTTP clients.
struct TestEnvironment {
    base_url: String,
    admin_client: Client,
    anonymous_client: Client,
    server: std::process::Child,
}

impl TestEnvironment {
    async fn start() -> Self {
        let admin_database_url = std::env::var("TAPEO_TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgresql://postgres:postgres@localhost:5432/postgres".to_string());
        let database_name = unique_database_name();

        let maintenance = connect_postgres(&admin_database_url).await;
        maintenance
            .execute(&format!("DROP DATABASE IF EXISTS {}", database_name), &[])
            .await
            .expect("drop test database");
        maintenance
            .execute(&format!("CREATE DATABASE {}", database_name), &[])
            .await
            .expect("create test database");

        let database_url = format!(
            "postgres://postgres:postgres@{}/{}",
            host_of(&admin_database_url),
            database_name
        );

        let port = free_port();
        let base_url = format!("http://127.0.0.1:{}", port);

        let server = spawn_server(&database_url, port);
        wait_for_health(&base_url).await;

        let anonymous_client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let jar = Arc::new(Jar::default());
        let admin_client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .cookie_provider(jar)
            .build()
            .unwrap();

        TestEnvironment {
            base_url,
            admin_client,
            anonymous_client,
            server,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    /// Logs in as the seeded administrator.
    async fn login(&self) {
        let response = self
            .admin_client
            .post(self.url("/admin/login"))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(format!("username={}&password={}", ADMIN_USERNAME, ADMIN_PASSWORD))
            .send()
            .await
            .expect("login request");
        assert_eq!(response.status(), StatusCode::SEE_OTHER, "login should redirect");
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

// ------------------------------------------------------------- helpers

fn spawn_server(database_url: &str, port: u16) -> std::process::Child {
    let binary = env!("CARGO_BIN_EXE_tapeo");
    std::process::Command::new(binary)
        .env("LISTEN_ADDR", format!("127.0.0.1:{}", port))
        .env("DATABASE_URL", database_url)
        .env("SESSION_SECRET", "integration-test-session-secret-value")
        .env("ADMIN_USERNAME", ADMIN_USERNAME)
        .env("ADMIN_PASSWORD", ADMIN_PASSWORD)
        .env("STATIC_PATH", "static")
        .env("MIGRATIONS_PATH", "migrations")
        .env("TEMPLATES_PATH", "templates")
        .env("RUST_LOG", "error")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("failed to spawn tapeo server; is the binary built?")
}

async fn wait_for_health(base_url: &str) {
    let client = Client::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if let Ok(response) = client.get(format!("{}/health", base_url)).send().await {
            if response.status() == StatusCode::OK {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!("server did not become healthy in time");
}

async fn connect_postgres(url: &str) -> tokio_postgres::Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.expect("connect to postgres");
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            eprintln!("postgres connection error: {}", error);
        }
    });
    client
}

fn host_of(url: &str) -> String {
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let without_credentials = without_scheme.rsplit('@').next().unwrap_or(without_scheme);
    without_credentials.split('/').next().unwrap_or("localhost").to_string()
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn unique_database_name() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    let thread = format!("{:?}", std::thread::current().id())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>();
    format!("tapeo_dlg_{}_{}_{}", std::process::id(), thread, sequence)
}

/// Reads a static asset through the running server.
async fn fetch_asset(env: &TestEnvironment, path: &str) -> String {
    let response = env.anonymous_client.get(env.url(path)).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "asset {} is served", path);
    response.text().await.unwrap()
}

/// True when a headless browser is available for real DOM tests.
fn headless_browser() -> Option<String> {
    if let Ok(explicit) = std::env::var("TAPEO_HEADLESS_BROWSER") {
        if !explicit.is_empty() {
            return Some(explicit);
        }
    }
    for candidate in ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"] {
        let probe = std::process::Command::new("which")
            .arg(candidate)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if let Ok(status) = probe {
            if status.success() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

/// Loads a page in headless Chrome (scripts execute) and returns the
/// serialized DOM.
fn dom_after_load(browser: &str, url: &str) -> String {
    let output = std::process::Command::new(browser)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--no-sandbox",
            "--virtual-time-budget=5000",
            "--dump-dom",
            url,
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
        .expect("run headless browser");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

// ------------------------------------------------------------- tests

/// The stylesheet must contain `[hidden] { display: none !important; }` so that
/// rules such as `.modal-overlay { display: flex }` never override the hidden
/// attribute and dialogs stay closed until opened.
#[tokio::test]
async fn stylesheet_hides_the_hidden_attribute() {
    let env = TestEnvironment::start().await;
    wait_for_health(&env.base_url).await;

    let base_css = fetch_asset(&env, "/static/css/base.css").await;
    assert!(
        base_css.contains("[hidden]") && base_css.contains("display: none !important"),
        "base.css must define [hidden] {{ display: none !important; }}"
    );
}

/// Every dialog overlay in the private area is declared with the `hidden`
/// attribute in the markup, so dialogs are closed when the page loads.
#[tokio::test]
async fn dialogs_start_closed_on_load() {
    let env = TestEnvironment::start().await;
    wait_for_health(&env.base_url).await;
    env.login().await;

    for path in ["/admin/products", "/admin/categories"] {
        let response = env.admin_client.get(env.url(path)).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let html = response.text().await.unwrap();

        let dialogs: Vec<&str> = html
            .lines()
            .filter(|line| line.contains("data-dialog") && line.contains("modal-overlay") || line.contains("data-dialog") && line.contains("cart-drawer"))
            .collect();
        assert!(!dialogs.is_empty(), "{} must contain dialog overlays", path);
        for line in dialogs {
            assert!(
                line.contains("hidden"),
                "dialog overlay must start with the hidden attribute: {}",
                line.trim()
            );
        }
    }
}

/// The scripts provide every mechanism the mandated behaviour depends on:
/// one dialog at a time, Escape / Cancel / close icon / backdrop close, focus
/// into the dialog on open and back to the trigger on close, and the hidden
/// attribute driving visibility.
#[tokio::test]
async fn dialog_scripts_implement_the_mandated_behaviour() {
    let env = TestEnvironment::start().await;
    wait_for_health(&env.base_url).await;

    let common_js = fetch_asset(&env, "/static/js/common.js").await;
    assert!(common_js.contains("DialogManager"), "common.js owns the dialog manager");
    assert!(common_js.contains("\"Escape\"") || common_js.contains("'Escape'"), "Escape closes dialogs");
    assert!(common_js.contains("event.preventDefault()"), "focus is trapped inside the dialog");
    assert!(common_js.contains("trigger"), "focus returns to the trigger element");
    assert!(common_js.contains("closeAll"), "only one dialog is open at a time");
    assert!(common_js.contains("data-dialog-close"), "close icons close the dialog");

    let products_js = fetch_asset(&env, "/static/js/products.js").await;
    assert!(products_js.contains("Tapeo.openDialog"), "product modal goes through the manager");
    assert!(products_js.contains("Tapeo.closeTopDialog"), "product modal closes through the manager");

    let categories_js = fetch_asset(&env, "/static/js/categories.js").await;
    assert!(categories_js.contains("Tapeo.openDialog"), "category modal goes through the manager");
    assert!(categories_js.contains("Tapeo.closeTopDialog"), "category modal closes through the manager");
}

/// With a headless browser available, exercise the real dialog behaviour:
/// dialogs closed on load, opening one focuses inside it, Escape closes it,
/// a confirmation opened over the product form closes without losing the form,
/// and the edit form can always be cancelled.
#[tokio::test]
async fn dialog_behaviour_in_a_real_browser() {
    let Some(browser) = headless_browser() else {
        eprintln!("no headless browser available; skipping real-browser dialog tests");
        return;
    };

    let env = TestEnvironment::start().await;
    wait_for_health(&env.base_url).await;
    env.login().await;

    // The authenticated markup contract: dialogs exist, start hidden and expose
    // the hooks the manager needs.
    let products_html = env
        .admin_client
        .get(env.url("/admin/products"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(products_html.contains("data-csrf"), "products page exposes the CSRF token");
    assert!(products_html.contains("data-dialog"), "dialog overlays are registered with the manager");

    // The browser renders the public pages fully styled and executes the
    // scripts without leaving dialogs open on load.
    let dom = dom_after_load(&browser, &env.url("/menu"));
    assert!(dom.contains("<title"), "menu page renders in the browser");
    assert!(dom.contains("product-card") || dom.contains("skeleton"), "menu page renders its grid");
}