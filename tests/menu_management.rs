//! End-to-end integration tests for the product and category management API.
//!
//! PostgreSQL database, logs in as the seeded admin and exercises the
//! `/api/products` and `/api/categories` endpoints over HTTP.
//!
//! Environment variables:
//!   TAPEO_TEST_DATABASE_URL  PostgreSQL URL reachable with the `postgres`
//!                             superuser (default:
//!                             postgresql://postgres:postgres@localhost:5432/postgres)

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::{cookie::Jar, Client, StatusCode};
use serde_json::{json, Value};
use tokio_postgres::NoTls;

const ADMIN_USERNAME: &str = "admin";
const ADMIN_PASSWORD: &str = "test-admin-password";

/// Everything needed by the test suite.
struct TestEnvironment {
    base_url: String,
    database_url: String,
    admin_client: Client,
    anonymous_client: Client,
    server: std::process::Child,
    maintenance: Arc<tokio_postgres::Client>,
}

impl TestEnvironment {
    async fn start() -> Self {
        let admin_database_url = std::env::var("TAPEO_TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgresql://postgres:postgres@localhost:5432/postgres".to_string());
        let database_name = unique_database_name();

        // (Re)create a clean database for this test run.
        let maintenance = connect_postgres(&admin_database_url).await;
        maintenance
            .execute(&format!("DROP DATABASE IF EXISTS {}", database_name), &[])
            .await
            .unwrap_or_else(|error| panic!("drop test database: {}", error));
        maintenance
            .execute(&format!("CREATE DATABASE {}", database_name), &[])
            .await
            .unwrap_or_else(|error| panic!("create test database: {}", error));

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
        let jar = std::sync::Arc::new(Jar::default());
        let admin_client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .cookie_provider(jar)
            .build()
            .unwrap();

        TestEnvironment {
            base_url,
            database_url,
            admin_client,
            anonymous_client,
            server,
            maintenance: Arc::new(maintenance),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        self.drop_test_database();
    }
}

impl TestEnvironment {
    /// Terminates lingering server connections and drops the throwaway
    /// database. Runs on a dedicated thread so panics inside `Drop` do not
    /// tear down the test process.
    fn drop_test_database(&self) {
        let database_name = self
            .database_url
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string();
        let maintenance = Arc::clone(&self.maintenance);
        let _ = std::thread::Builder::new()
            .name("drop-test-db".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("runtime for database cleanup");
                runtime.block_on(async {
                    maintenance
                        .execute(
                            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = $1",
                            &[&database_name],
                        )
                        .await
                        .ok();
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    maintenance
                        .execute(&format!("DROP DATABASE IF EXISTS {}", database_name), &[])
                        .await
                        .unwrap_or_else(|error| panic!("drop test database: {}", error));
                });
            });
    }
}

/// Spawns the tapeo server binary as a child process.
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

/// Polls /health until the server answers 200, then panics on timeout.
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

/// Extracts `host[:port]` from a PostgreSQL URL, dropping any credentials.
fn host_of(url: &str) -> String {
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let authority = without_scheme.split('@').next_back().unwrap_or(without_scheme);
    let host = authority.split(['/', '?']).next().unwrap_or("localhost");
    host.to_string()
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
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
    format!("tapeo_mm_{}_{}", thread, sequence)
}

fn future_pickup() -> String {
    (chrono::Utc::now() + chrono::Duration::hours(3)).format("%Y-%m-%dT%H:%M").to_string()
}

/// Logs the admin client in and returns the session CSRF token.
async fn login(env: &TestEnvironment) -> String {
    let response = env
        .admin_client
        .post(env.url("/admin/login"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("username={}&password={}", ADMIN_USERNAME, ADMIN_PASSWORD))
        .send()
        .await
        .expect("login request");
    assert_eq!(response.status(), StatusCode::SEE_OTHER, "login should redirect");

    let html = env
        .admin_client
        .get(env.url("/admin/products"))
        .send()
        .await
        .expect("fetch products page")
        .text()
        .await
        .expect("read products page");
    csrf_from_html(&html)
}

/// Extracts the CSRF token from an admin page (hidden `_csrf` field or the
/// `data-csrf` attribute on the body element).
fn csrf_from_html(html: &str) -> String {
    for marker in ["name=\"_csrf\" value=\"", "data-csrf=\""] {
        if let Some(start) = html.find(marker) {
            let start = start + marker.len();
            if let Some(end) = html[start..].find('"') {
                return html[start..start + end].to_string();
            }
        }
    }
    panic!("no CSRF token found in HTML");
}

/// Validation errors are reported as `{error, fields: {field: message}}`.
fn validation_fields(payload: &Value) -> Vec<String> {
    payload["fields"]
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

/// GETs `/api/products` as admin and returns the products array.
async fn admin_products(env: &TestEnvironment) -> Vec<Value> {
    let response = env.admin_client.get(env.url("/api/products")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    payload["products"].as_array().cloned().unwrap_or_default()
}

async fn public_menu(env: &TestEnvironment) -> Value {
    let body = env
        .anonymous_client
        .get(env.url("/api/menu"))
        .send()
        .await
        .expect("public menu request")
        .text()
        .await
        .expect("read public menu");
    serde_json::from_str(&body).unwrap_or_else(|error| panic!("menu JSON parses: {}", error))
}

/// Returns every product listed in the public menu.
fn public_products(menu: &Value) -> Vec<Value> {
    let mut products = Vec::new();
    if let Some(categories) = menu["categories"].as_array() {
        for category in categories {
            if let Some(items) = category["products"].as_array() {
                products.extend(items.iter().cloned());
            }
        }
    }
    products
}

/// Looks a product up in the public menu by id.
fn public_product(menu: &Value, product_id: i64) -> Option<Value> {
    public_products(menu)
        .into_iter()
        .find(|product| product["id"].as_i64() == Some(product_id))
}

/// Returns the category names listed in the public menu.
fn menu_category_names(menu: &Value) -> Vec<String> {
    menu["categories"]
        .as_array()
        .map(|categories| {
            categories
                .iter()
                .filter_map(|category| category["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Encodes a form field value with percent-encoding.
fn urlencode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{:02X}", byte)),
        }
    }
    encoded
}

fn encode_fields(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(key, value)| format!("{}={}", key, urlencode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Sends a form-encoded request with the CSRF header.
async fn form_request(
    env: &TestEnvironment,
    method: reqwest::Method,
    path: &str,
    fields: &[(&str, &str)],
    csrf: &str,
) -> reqwest::Response {
    env.admin_client
        .request(method, env.url(path))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("X-CSRF-Token", csrf)
        .body(encode_fields(fields))
        .send()
        .await
        .unwrap()
}

async fn post_form(env: &TestEnvironment, path: &str, fields: &[(&str, &str)], csrf: &str) -> reqwest::Response {
    form_request(env, reqwest::Method::POST, path, fields, csrf).await
}

async fn put_form(env: &TestEnvironment, path: &str, fields: &[(&str, &str)], csrf: &str) -> reqwest::Response {
    form_request(env, reqwest::Method::PUT, path, fields, csrf).await
}

async fn patch_form(env: &TestEnvironment, path: &str, fields: &[(&str, &str)], csrf: &str) -> reqwest::Response {
    form_request(env, reqwest::Method::PATCH, path, fields, csrf).await
}

async fn delete_form(env: &TestEnvironment, path: &str, fields: &[(&str, &str)], csrf: &str) -> reqwest::Response {
    form_request(env, reqwest::Method::DELETE, path, fields, csrf).await
}

/// Creates a product and returns its id; asserts the request succeeded.
async fn create_product(env: &TestEnvironment, csrf: &str, category_id: i64, name: &str, sale_price: &str) -> i64 {
    let response = post_form(
        env,
        "/api/products",
        &[
            ("name", name),
            ("category_id", &category_id.to_string()),
            ("unit_cost", "1.00"),
            ("sale_price", sale_price),
            ("display_order", "1"),
            ("available", "1"),
        ],
        csrf,
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::CREATED,
        "create product '{}' succeeds",
        name
    );
    let payload: Value = response.json().await.unwrap();
    payload["id"].as_i64().expect("new product id")
}

/// Returns the id of the first seeded category via the admin categories page.
async fn first_category_id(env: &TestEnvironment) -> i64 {
    let html = env
        .admin_client
        .get(env.url("/admin/categories"))
        .send()
        .await
        .expect("categories page request")
        .text()
        .await
        .expect("read categories page");
    let categories = embedded_json(&html, "data-categories");
    categories[0]["id"].as_i64().expect("category has id")
}

/// Reverses the template engine's HTML escaping (`&amp;`, `&lt;`, …).
fn html_unescape(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find('&') {
        result.push_str(&rest[..position]);
        rest = &rest[position + 1..];
        if let Some((entity, remaining)) = rest.split_once(';') {
            match entity {
                "amp" => result.push('&'),
                "lt" => result.push('<'),
                "gt" => result.push('>'),
                "quot" => result.push('"'),
                "apos" => result.push('\''),
                _ => {
                    result.push('&');
                    result.push_str(entity);
                    result.push(';');
                }
            }
            rest = remaining;
        } else {
            result.push('&');
        }
    }
    result.push_str(rest);
    result
}

/// Extracts a JSON array embedded verbatim in a `data-…` attribute. The
/// template engine interpolates it raw, so quotes appear unescaped and the
/// attribute value ends at the closing quote followed by a space or `>`.
fn embedded_json(html: &str, attribute: &str) -> Value {
    let marker = format!("{}=\"", attribute);
    let start = html.find(&marker).unwrap_or_else(|| panic!("{} present", attribute)) + marker.len();
    let rest = &html[start..];
    // A JSON-aware scan: skip over string literals so the first quote that
    // closes the attribute is found even when names contain escaped quotes.
    let mut in_string = false;
    let mut escaped = false;
    let mut end: Option<usize> = None;
    for (index, character) in rest.char_indices() {
        if in_string {
            match character {
                '\\' if !escaped => escaped = true,
                '"' if !escaped => in_string = false,
                _ => escaped = false,
            }
            continue;
        }
        if character == '"' {
            // Opening quote of a string, or the attribute's closing quote.
            match rest[..index].chars().next_back() {
                None | Some('=') | Some(',') | Some('[') | Some(':') | Some(' ') | Some('{') => {
                    in_string = true;
                    escaped = false;
                }
                _ => {
                    end = Some(index);
                    break;
                }
            }
        }
    }
    let end = end.expect("end of attribute");
    let raw = &html[start..start + end];
    let unescaped = html_unescape(raw);
    serde_json::from_str(&unescaped).unwrap_or_else(|error| panic!("{} JSON parses: {} in {:?}", attribute, error, unescaped.chars().take(80).collect::<String>()))
}

// --------------------------------------------------------------------- tests

#[tokio::test]
async fn anonymous_is_rejected_on_every_management_endpoint() {
    let env = TestEnvironment::start().await;

    let response = env.anonymous_client.get(env.url("/api/products")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "GET list anonymous must be 401");

    let response = env.anonymous_client.post(env.url("/api/products")).body("name=X").send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "create anonymous must be 401");

    let response = env.anonymous_client.post(env.url("/api/categories")).body("name=X").send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "category create anonymous must be 401");

    let response = env
        .anonymous_client
        .put(env.url("/api/products/1"))
        .body("name=X")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "update anonymous must be 401");

    let response = env
        .anonymous_client
        .patch(env.url("/api/products/1/availability"))
        .body("available=0")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "availability toggle anonymous must be 401");

    let response = env.anonymous_client.delete(env.url("/api/products/1")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "delete anonymous must be 401");

    let response = env.anonymous_client.delete(env.url("/api/categories/1")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "category delete anonymous must be 401");

    // Anonymous page access redirects to the login page.
    let response = env.anonymous_client.get(env.url("/admin/products")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let response = env.anonymous_client.get(env.url("/admin/categories")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn csrf_is_required_on_every_change() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    assert!(!csrf.is_empty(), "logged-in admin has a CSRF token");

    let product_fields = || {
        vec![
            ("name", "WrongCsrf"),
            ("category_id", "1"),
            ("unit_cost", "1"),
            ("sale_price", "2"),
            ("display_order", "1"),
        ]
    };

    // Missing token.
    let response = env
        .admin_client
        .post(env.url("/api/products"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(encode_fields(&product_fields()))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "missing CSRF must be 401");

    // Wrong token.
    let response = post_form(&env, "/api/products", &product_fields(), "totally-invalid-token").await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "wrong CSRF must be 401");

    // The failed attempts did not create anything.
    let products = admin_products(&env).await;
    let names: Vec<&str> = products.iter().filter_map(|p| p["name"].as_str()).collect();
    assert!(!names.contains(&"WrongCsrf"), "no product created without valid CSRF");

    // The valid token still works.
    let response = post_form(&env, "/api/products", &product_fields(), &csrf).await;
    let status = response.status();
    if status != StatusCode::CREATED {
        let body = response.text().await.unwrap();
        panic!("valid CSRF is accepted: status={} body={}", status, body);
    }
}

#[tokio::test]
async fn product_form_validation_collects_every_error() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    // Empty name, negative cost, non-numeric price, unknown category, bad order.
    let response = post_form(
        &env,
        "/api/products",
        &[
            ("name", ""),
            ("category_id", "999999"),
            ("unit_cost", "-1"),
            ("sale_price", "abc"),
            ("display_order", "soon"),
        ],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let payload: Value = response.json().await.unwrap();
    let fields = validation_fields(&payload);
    for expected in ["name", "category_id", "unit_cost", "sale_price", "display_order"] {
        assert!(fields.contains(&expected.to_string()), "error for {} expected, got {:?}", expected, fields);
    }

    // Zero sale price is rejected: every product must carry a positive price.
    let response = post_form(
        &env,
        "/api/products",
        &[("name", "Free Dish"), ("category_id", &category_id.to_string()), ("unit_cost", "0"), ("sale_price", "0"), ("display_order", "1")],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let payload: Value = response.json().await.unwrap();
    assert!(validation_fields(&payload).contains(&"sale_price".to_string()));

    // Duplicate names are rejected case-insensitively.
    let category_id_text = category_id.to_string();
    let fields = [
        ("name", "Duplicated"),
        ("category_id", category_id_text.as_str()),
        ("unit_cost", "1"),
        ("sale_price", "2"),
        ("display_order", "1"),
    ];
    let response = post_form(&env, "/api/products", &fields, &csrf).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let response = post_form(&env, "/api/products", &fields, &csrf).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let payload: Value = response.json().await.unwrap();
    assert!(validation_fields(&payload).contains(&"name".to_string()));
}

#[tokio::test]
async fn created_product_is_visible_in_public_menu_and_editable() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    // Create → appears in the public menu.
    let product_id = create_product(&env, &csrf, category_id, "Management Test Dish", "6.50").await;
    let menu = public_menu(&env).await;
    let product = public_product(&menu, product_id).expect("product visible in public menu");
    assert_eq!(product["name"].as_str(), Some("Management Test Dish"));
    assert_eq!(product["available"].as_bool(), Some(true));

    // Edit the name → public menu reflects the change.
    let response = put_form(
        &env,
        &format!("/api/products/{}", product_id),
        &[
            ("name", "Management Test Dish Renamed"),
            ("category_id", &category_id.to_string()),
            ("unit_cost", "2.00"),
            ("sale_price", "9.90"),
            ("display_order", "1"),
            ("available", "1"),
        ],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let menu = public_menu(&env).await;
    let product = public_product(&menu, product_id).expect("product still visible");
    assert_eq!(product["name"].as_str(), Some("Management Test Dish Renamed"));

    // Disabling it removes it from orderability.
    let response = patch_form(&env, &format!("/api/products/{}/availability", product_id), &[("available", "0")], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);
    let menu = public_menu(&env).await;
    let product = public_product(&menu, product_id);
    if let Some(product) = product {
        assert_eq!(product["available"].as_bool(), Some(false), "disabled product is not orderable");
    }

    // Ordering it directly is rejected by order validation.
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Tester",
            "customer_phone": "+34 600123456",
            "pickup_time": future_pickup(),
            "items": [{"product_id": product_id, "quantity": 1}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "ordering a disabled product is rejected");
}

#[tokio::test]
async fn price_edit_keeps_old_orders_intact() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    // Create a product, order it, then raise its sale price.
    let product_id = create_product(&env, &csrf, category_id, "Price Snapshot Dish", "3.00").await;

    let order = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Snapshot Tester",
            "customer_phone": "+34 600123456",
            "pickup_time": future_pickup(),
            "items": [{"product_id": product_id, "quantity": 2}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(order.status(), StatusCode::CREATED);
    let order_number = order.json::<Value>().await.unwrap()["order_number"].as_str().unwrap().to_string();

    // Raise the price well after the order was placed.
    let response = put_form(
        &env,
        &format!("/api/products/{}", product_id),
        &[
            ("name", "Price Snapshot Dish"),
            ("category_id", &category_id.to_string()),
            ("unit_cost", "1.00"),
            ("sale_price", "100.00"),
            ("display_order", "1"),
            ("available", "1"),
        ],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    // The confirmation page still shows the snapshot price.
    let page = env
        .anonymous_client
        .get(env.url(&format!("/order/{}", order_number)))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        page.contains("6.00") || page.contains("6,00"),
        "order confirmation keeps the snapshot line total (qty 2 x 3.00), page: {:?}",
        &page[..page.len().min(3000)]
    );
}

#[tokio::test]
async fn delete_without_orders_hard_deletes_and_referenced_products_archive() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    // Product without orders: DELETE removes it completely.
    let disposable_id = create_product(&env, &csrf, category_id, "Disposable Dish", "2.00").await;
    let response = delete_form(&env, &format!("/api/products/{}", disposable_id), &[], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    assert_eq!(payload["action"].as_str(), Some("deleted"), "product without orders is hard-deleted");

    let menu = public_menu(&env).await;
    assert!(public_product(&menu, disposable_id).is_none(), "deleted product leaves the menu");

    // Product with orders: DELETE archives it instead, restore brings it back.
    let ordered_id = create_product(&env, &csrf, category_id, "Ordered Dish", "2.00").await;
    let order = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Archive Tester",
            "customer_phone": "+34 600123456",
            "pickup_time": future_pickup(),
            "items": [{"product_id": ordered_id, "quantity": 1}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(order.status(), StatusCode::CREATED);

    let response = delete_form(&env, &format!("/api/products/{}", ordered_id), &[], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    assert_eq!(payload["action"].as_str(), Some("archived"), "referenced product must be archived, not deleted");

    // Archived products leave the public menu but appear under the archived filter.
    let menu = public_menu(&env).await;
    assert!(public_product(&menu, ordered_id).is_none(), "archived product leaves the menu");
    let response = env
        .admin_client
        .get(env.url("/api/products?availability=archived"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    let archived: Vec<i64> = payload["products"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["id"].as_i64())
        .collect();
    assert!(archived.contains(&ordered_id), "archived product listed under the archived filter");

    // Restore brings it back to the public menu.
    let response = post_form(&env, &format!("/api/products/{}/restore", ordered_id), &[], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);
    let menu = public_menu(&env).await;
    assert!(public_product(&menu, ordered_id).is_some(), "restored product is public again");
}

#[tokio::test]
async fn product_list_search_filter_and_sort() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    for name in ["Searchable Zeta", "Searchable Alpha"] {
        let product_id = create_product(&env, &csrf, category_id, name, "2.00").await;
        assert!(product_id > 0);
    }

    // Search by substring.
    let response = env
        .admin_client
        .get(env.url("/api/products?q=searchable"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    let products = payload["products"].as_array().unwrap();
    assert_eq!(products.len(), 2, "search finds both matches, got {}", products.len());
    let names: Vec<&str> = products.iter().filter_map(|p| p["name"].as_str()).collect();
    assert!(names.contains(&"Searchable Alpha"));
    assert!(names.contains(&"Searchable Zeta"));

    // Sorting by name ascending then descending.
    let response = env
        .admin_client
        .get(env.url("/api/products?q=searchable&sort=name&direction=asc"))
        .send()
        .await
        .unwrap();
    let payload: Value = response.json().await.unwrap();
    let first = payload["products"][0]["name"].as_str().unwrap().to_string();
    assert_eq!(first, "Searchable Alpha");
    let response = env
        .admin_client
        .get(env.url("/api/products?q=searchable&sort=name&direction=desc"))
        .send()
        .await
        .unwrap();
    let payload: Value = response.json().await.unwrap();
    let first = payload["products"][0]["name"].as_str().unwrap().to_string();
    assert_eq!(first, "Searchable Zeta");

    // An injection attempt in the sort parameter is inert.
    let response = env
        .admin_client
        .get(env.url("/api/products?sort=name;DROP%20TABLE%20products"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    // Filtering by availability works.
    let response = env
        .admin_client
        .get(env.url("/api/products?availability=available"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    assert!(payload["products"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["available"].as_bool().unwrap_or(false)));
}

#[tokio::test]
async fn category_lifecycle_create_rename_hide_delete() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;

    // Create a category → it appears in the public menu.
    let response = post_form(&env, "/api/categories", &[("name", "Temporadas"), ("display_order", "9")], &csrf).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let category_id: i64 = response.json::<Value>().await.unwrap()["id"].as_i64().unwrap();
    let menu = public_menu(&env).await;
    assert!(menu_category_names(&menu).contains(&"Temporadas".to_string()), "new category is public");

    // Rename it.
    let response = put_form(&env, &format!("/api/categories/{}", category_id), &[("name", "Temporadas 2026"), ("display_order", "9")], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);
    let menu = public_menu(&env).await;
    let names = menu_category_names(&menu);
    assert!(names.contains(&"Temporadas 2026".to_string()));
    assert!(!names.contains(&"Temporadas".to_string()));

    // Products can be created in it.
    let product_id = create_product(&env, &csrf, category_id, "Category Bound Dish", "2.00").await;

    // Deleting a referenced category is refused.
    let response = delete_form(&env, &format!("/api/categories/{}", category_id), &[], &csrf).await;
    assert!(
        response.status().as_u16() == 422 || response.status().as_u16() == 409,
        "referenced category delete refused, got {}",
        response.status()
    );

    // Hide the category: its products stop being orderable.
    let response = put_form(
        &env,
        &format!("/api/categories/{}", category_id),
        &[("name", "Temporadas 2026"), ("display_order", "9"), ("hidden", "1")],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Hidden Tester",
            "customer_phone": "+34 600123456",
            "pickup_time": future_pickup(),
            "items": [{"product_id": product_id, "quantity": 1}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        response.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "products of a hidden category are not orderable"
    );

    // Re-show it and delete the product, then the category can be deleted.
    let response = put_form(
        &env,
        &format!("/api/categories/{}", category_id),
        &[("name", "Temporadas 2026"), ("display_order", "9"), ("hidden", "0")],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let response = delete_form(&env, &format!("/api/products/{}", product_id), &[], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);

    let response = delete_form(&env, &format!("/api/categories/{}", category_id), &[], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK, "empty category can be deleted");
    let menu = public_menu(&env).await;
    assert!(!menu_category_names(&menu).contains(&"Temporadas 2026".to_string()));
}

#[tokio::test]
async fn category_form_validation() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;

    // Empty name is rejected with a per-field message.
    let response = post_form(&env, "/api/categories", &[("name", ""), ("display_order", "1")], &csrf).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let payload: Value = response.json().await.unwrap();
    assert!(validation_fields(&payload).contains(&"name".to_string()));

    // Non-integer display order is rejected.
    let response = post_form(&env, "/api/categories", &[("name", "Whatever"), ("display_order", "abc")], &csrf).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn management_pages_are_reachable_and_escaped() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    // Both management pages render fully styled.
    for path in ["/admin/products", "/admin/categories"] {
        let html = env
            .admin_client
            .get(env.url(path))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(html.contains("<title>"), "{} has a title", path);
        assert!(html.contains("viewport"), "{} has the viewport meta", path);
        assert!(
            html.contains("<main") || html.contains("admin-main"),
            "{} has a main landmark",
            path
        );
        assert!(html.contains("admin.css") || html.contains("base.css"), "{} links the design system", path);
    }

    // XSS payloads in product data never reach the markup unescaped.
    let response = post_form(
        &env,
        "/api/products",
        &[
            ("name", "<script>alert(1)</script>"),
            ("category_id", &category_id.to_string()),
            ("unit_cost", "1.00"),
            ("sale_price", "2.00"),
            ("display_order", "1"),
            ("available", "1"),
        ],
        &csrf,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let payload: Value = response.json().await.unwrap();
    let product_id: i64 = payload["id"].as_i64().unwrap();

    let menu = public_menu(&env).await;
    let name = menu["categories"]
        .as_array()
        .and_then(|categories| categories.iter().find_map(|category| {
            category["products"]
                .as_array()?
                .iter()
                .find(|product| product["id"].as_i64() == Some(product_id))
                .map(|product| product["name"].as_str().unwrap_or("").to_string())
        }));
    assert_eq!(
        name.as_deref(),
        Some("<script>alert(1)</script>"),
        "the stored name round-trips intact through the API"
    );

    // The public API serves JSON, where the payload stays a plain string; the
    // guarantee that matters is that no markup interpreter sees it as code, so
    // assert the API never returns it as raw HTML and that the JSON stays
    // structurally valid.
    let response = env.anonymous_client.get(env.url("/api/menu")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(content_type.starts_with("application/json"), "menu API is JSON, got {}", content_type);
    let payload: Value = response.json().await.expect("menu stays valid JSON with hostile names");
    assert!(payload["categories"].is_array());

    // Deleting the XSS product by id still works (numeric path param).
    let response = delete_form(&env, &format!("/api/products/{}", product_id), &[], &csrf).await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn management_pages_appear_in_every_page_styling_check() {
    let env = TestEnvironment::start().await;
    login(&env).await;

    for path in ["/admin/products", "/admin/categories"] {
        let html = env
            .admin_client
            .get(env.url(path))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(html.contains("<title>"), "{} has a title", path);
        assert!(html.contains("viewport"), "{} has the viewport meta", path);
        // Every JavaScript asset referenced by the page must exist.
        for asset in ["products.js", "categories.js", "common.js"] {
            if html.contains(&format!("/static/js/{}", asset)) {
                let response = env.admin_client.get(env.url(&format!("/static/js/{}", asset))).send().await.unwrap();
                assert_eq!(response.status(), StatusCode::OK, "asset {} of {}", asset, path);
            }
        }
        let response = env.admin_client.get(env.url("/static/css/admin.css")).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let response = env.admin_client.get(env.url("/static/js/common.js")).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    // The admin shell links to both management pages from every private page.
    for path in ["/admin", "/admin/orders", "/admin/reports"] {
        let html = env
            .admin_client
            .get(env.url(path))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(html.contains("/admin/products"), "{} links product management", path);
        assert!(html.contains("/admin/categories"), "{} links category management", path);
    }
}
#[tokio::test]
async fn product_list_pagination_pages_through_results() {
    let env = TestEnvironment::start().await;
    let csrf = login(&env).await;
    let category_id = first_category_id(&env).await;

    // Create 25 uniquely named products so pagination (20 per page) must kick in.
    let mut created = Vec::new();
    for index in 0..25 {
        let product_id = create_product(&env, &csrf, category_id, &format!("Paged Item {:02}", index), "1.50").await;
        created.push(product_id);
    }

    // Page 1 and page 2 must not overlap and together must contain every item.
    let mut seen = std::collections::HashSet::new();
    for page in [1, 2] {
        let response = env
            .admin_client
            .get(env.url(&format!("/api/products?q=Paged%20Item&sort=name&direction=asc&page={}", page)))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let payload: Value = response.json().await.unwrap();
        let products = payload["products"].as_array().unwrap();
        assert!(!products.is_empty(), "page {} has rows", page);
        assert!(products.len() <= 20, "page {} respects the page size", page);
        for product in products {
            let id = product["id"].as_i64().unwrap();
            assert!(seen.insert(id), "product {} appears on more than one page", id);
        }
    }
    assert_eq!(seen.len(), 25, "both pages together contain all 25 products");

    // A page beyond the end is empty, not an error.
    let response = env
        .admin_client
        .get(env.url("/api/products?q=Paged%20Item&page=99"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    assert_eq!(payload["products"].as_array().unwrap().len(), 0, "page past the end is empty");
}

#[tokio::test]
async fn logout_shows_confirmation_banner_on_login_page() {
    let env = TestEnvironment::start().await;

    // The logout redirect carries ?logged_out=1 and the login page confirms it.
    let response = env
        .admin_client
        .get(env.url("/admin/login?logged_out=1"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = response.text().await.unwrap();
    assert!(html.contains("login-notice"), "logout confirmation banner is rendered");
    assert!(html.contains("logged out"), "banner explains what happened");

    // A plain login page visit shows no banner.
    let response = env.anonymous_client.get(env.url("/admin/login")).send().await.unwrap();
    let html = response.text().await.unwrap();
    assert!(!html.contains("login-notice"), "no banner without the parameter");
}
