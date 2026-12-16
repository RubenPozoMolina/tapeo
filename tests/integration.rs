//! End-to-end integration tests for tapeo.
//!
//! These tests spawn the real application binary against a real PostgreSQL
//! database and exercise every public and private endpoint over HTTP.
//!
//! Environment variables:
//!   TAPEO_TEST_DATABASE_URL  PostgreSQL URL of a server the test runner can
//!                             reach with the `postgres` superuser
//!                             (default: postgresql://postgres:postgres@localhost:5432/postgres)
//!
//! Run with: cargo test --test integration -- --test-threads=1

use std::time::{Duration, Instant};

use reqwest::{cookie::Jar, Client, StatusCode};
use serde_json::{json, Value};
use tokio_postgres::NoTls;

const ADMIN_USERNAME: &str = "admin";
const ADMIN_PASSWORD: &str = "test-admin-password";

/// Everything needed by the test suite.
struct TestEnvironment {
    base_url: String,
    #[allow(dead_code)]
    database_url: String,
    admin_client: Client,
    anonymous_client: Client,
    server: std::process::Child,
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

        let anonymous_client = Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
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
        .env("RUST_LOG", "warn")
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
    panic!("server did not become healthy within 30s");
}

/// Connects to PostgreSQL and spawns the connection task.
async fn connect_postgres(url: &str) -> tokio_postgres::Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls)
        .await
        .expect("connect postgres");
    tokio::spawn(async move {
        let _ = connection.await;
    });
    client
}

fn host_of(url: &str) -> String {
    // postgresql://user:pass@host:port/db -> host[:port]
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let without_credentials = without_scheme.rsplit('@').next().unwrap_or(without_scheme);
    without_credentials.split('/').next().unwrap_or("localhost").to_string()
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// Builds a database name that is unique across concurrently running tests.
fn unique_database_name() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    // PostgreSQL folds unquoted identifiers to lowercase, so keep the whole
    // name lowercase to guarantee the connection URL matches the catalog.
    let thread = format!("{:?}", std::thread::current().id())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>();
    format!("tapeo_it_{}_{}_{}", std::process::id(), thread, sequence)
}

fn future_pickup() -> String {
    (chrono::Utc::now() + chrono::Duration::hours(2))
        .format("%Y-%m-%dT%H:%M")
        .to_string()
}

fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

/// Logs in as admin through the real login form; panics on failure.
async fn login(client: &Client, base_url: &str) {
    let response = client
        .post(format!("{}/admin/login", base_url))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("username={}&password={}", ADMIN_USERNAME, ADMIN_PASSWORD))
        .send()
        .await
        .expect("login request");
    assert_eq!(response.status(), StatusCode::SEE_OTHER, "login should redirect");
}

/// Extracts the _csrf hidden input value from an admin HTML page.
fn csrf_from_html(html: &str) -> String {
    let marker = "name=\"_csrf\" value=\"";
    let start = html.find(marker).expect("csrf hidden field present") + marker.len();
    let end = start + html[start..].find('"').expect("closing quote");
    html[start..end].to_string()
}

/// Validation errors are reported as `{error, fields: {field: message}}`.
fn validation_field_names(payload: &Value) -> Vec<String> {
    payload["fields"]
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

async fn body_text(response: reqwest::Response) -> String {
    response.text().await.expect("read response body")
}

// --------------------------------------------------------------------- tests

#[tokio::test]
async fn full_application_end_to_end() {
    let env = TestEnvironment::start().await;
    health_endpoint(&env).await;
    let menu = menu_endpoint(&env).await;
    let product_id = first_available_product_id(&menu);
    let unavailable_product_id = unavailable_product_id(&menu);

    order_validation_errors(&env, product_id, unavailable_product_id).await;
    let order_number = successful_order(&env, product_id).await;
    confirmation_page(&env, &order_number).await;
    unknown_order_confirmation_is_404(&env).await;

    anonymous_private_pages_redirect(&env).await;
    login_flow(&env).await;
    let csrf = orders_page_and_extract_csrf(&env).await;
    status_update_flow(&env, &order_number, &csrf).await;
    reports_endpoints(&env, product_id, &csrf).await;
    xss_is_escaped(&env).await;
    admin_menu_and_dashboard(&env).await;
    logout_flow(&env).await;
    look_and_feel(&env).await;
}

async fn health_endpoint(env: &TestEnvironment) {
    let response = env.anonymous_client.get(env.url("/health")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    assert_eq!(payload["status"], "ok");
}

/// Fetches the JSON menu and asserts the seeded categories exist.
async fn menu_endpoint(env: &TestEnvironment) -> Value {
    let response = env.anonymous_client.get(env.url("/api/menu")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    let categories = payload["categories"].as_array().expect("categories array");
    assert!(!categories.is_empty(), "menu must not be empty");
    let names: Vec<&str> = categories.iter().filter_map(|c| c["name"].as_str()).collect();
    for expected in ["Tapas", "Mains", "Drinks"] {
        assert!(names.contains(&expected), "menu should contain category {}", expected);
    }
    payload
}

fn first_available_product_id(menu: &Value) -> i64 {
    menu["categories"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|category| category["products"].as_array().unwrap().iter())
        .filter(|product| product["available"].as_bool().unwrap_or(false))
        .map(|product| product["id"].as_i64().unwrap())
        .find(|id| *id > 0)
        .expect("at least one available product")
}

fn unavailable_product_id(menu: &Value) -> Option<i64> {
    menu["categories"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|category| category["products"].as_array().unwrap().iter())
        .filter(|product| product["available"].as_bool() == Some(false))
        .map(|product| product["id"].as_i64().unwrap())
        .next()
}

async fn order_validation_errors(env: &TestEnvironment, _product_id: i64, unavailable: Option<i64>) {
    // Empty name, bad phone, past pickup time, missing items: all reported together.
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "",
            "customer_phone": "123",
            "pickup_time": "2020-01-01T10:00",
            "notes": "",
            "items": []
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let payload: Value = response.json().await.unwrap();
    let field_names = validation_field_names(&payload);
    for expected in ["customer_name", "customer_phone", "pickup_time", "items"] {
        assert!(field_names.iter().any(|name| name == expected), "error for {} expected, got {:?}", expected, field_names);
    }

    // Unknown product is rejected.
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Tester",
            "customer_phone": "600123456",
            "pickup_time": future_pickup(),
            "items": [{"product_id": 999999, "quantity": 1}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Unavailable product is rejected.
    if let Some(unavailable) = unavailable {
        let response = env
            .anonymous_client
            .post(env.url("/api/orders"))
            .json(&json!({
                "customer_name": "Tester",
                "customer_phone": "600123456",
                "pickup_time": future_pickup(),
                "items": [{"product_id": unavailable, "quantity": 1}]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // Malformed JSON is a 400.
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .header("Content-Type", "application/json")
        .body("{not json")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

/// Places a valid order and returns its order number.
async fn successful_order(env: &TestEnvironment, product_id: i64) -> String {
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Integration Tester",
            "customer_phone": "+34 600 123 456",
            "pickup_time": future_pickup(),
            "notes": "Extra spicy please",
            "items": [
                {"product_id": product_id, "quantity": 2},
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let payload: Value = response.json().await.unwrap();
    let number = payload["order_number"].as_str().expect("order_number").to_string();
    assert!(number.starts_with("T-"), "order number shape: {}", number);
    number
}

async fn confirmation_page(env: &TestEnvironment, order_number: &str) {
    let response = env.anonymous_client.get(env.url(&format!("/order/{}", order_number))).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(html.contains(order_number), "confirmation shows the order number");
    assert!(html.contains("Integration Tester"), "confirmation shows the customer name");
    assert!(html.contains("Extra spicy please"), "confirmation shows the notes");
    assert!(html.contains("order-number"), "confirmation uses the design system");
}

async fn unknown_order_confirmation_is_404(env: &TestEnvironment) {
    let response = env.anonymous_client.get(env.url("/order/T-NOPE01")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

async fn anonymous_private_pages_redirect(env: &TestEnvironment) {
    for path in ["/admin", "/admin/dashboard", "/admin/orders", "/admin/reports", "/admin/products", "/admin/categories"] {
        let response = env.anonymous_client.get(env.url(path)).send().await.unwrap();
        assert_eq!(
            response.status(),
            StatusCode::SEE_OTHER,
            "{} should redirect anonymous visitors",
            path
        );
        assert_eq!(response.headers().get("location").unwrap(), "/admin/login");
    }
    // API paths answer JSON 401 instead of redirecting.
    let response = env.anonymous_client.get(env.url("/api/reports/cost")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

async fn login_flow(env: &TestEnvironment) {
    // Wrong password keeps the visitor on the login page.
    let response = env
        .admin_client
        .post(env.url("/admin/login"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("username={}&password=wrong-password", ADMIN_USERNAME))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(body_text(response).await.contains("Invalid username or password"));

    // Correct credentials redirect to /admin.
    login(&env.admin_client, &env.base_url).await;
    let response = env.admin_client.get(env.url("/admin")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

async fn orders_page_and_extract_csrf(env: &TestEnvironment) -> String {
    let response = env.admin_client.get(env.url("/admin/orders")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(html.contains("Integration Tester"), "orders page lists the new order");
    csrf_from_html(&html)
}

async fn status_update_flow(env: &TestEnvironment, order_number: &str, csrf: &str) {
    // Find the order id through the repository-level HTTP surface: the orders
    // page embeds data-order-id on each row.
    let response = env.admin_client.get(env.url("/admin/orders")).send().await.unwrap();
    let html = body_text(response).await;
    let row_marker = "data-order-id=\"";
    let order_id = extract_order_id_for_number(&html, order_number).expect("order row present");

    // Missing CSRF token is rejected (page paths redirect to login).
    let response = env
        .admin_client
        .post(env.url(&format!("/admin/orders/{}/status", order_id)))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body("status=preparing")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);

    // Valid update succeeds.
    let response = env
        .admin_client
        .post(env.url(&format!("/admin/orders/{}/status", order_id)))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("_csrf={}&status=preparing", csrf))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let payload: Value = response.json().await.unwrap();
    assert_eq!(payload["status"], "preparing");

    // Invalid status is rejected.
    let response = env
        .admin_client
        .post(env.url(&format!("/admin/orders/{}/status", order_id)))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("_csrf={}&status=exploded", csrf))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let _ = row_marker;
}

/// Finds the data-order-id of the row whose first cell is the order number.
fn extract_order_id_for_number(html: &str, order_number: &str) -> Option<String> {
    let needle = format!(">{}</td>", order_number);
    let position = html.find(&needle)?;
    let window = &html[..position];
    let start = window.rfind("data-order-id=\"")? + "data-order-id=\"".len();
    let end = start + window[start..].find('"')?;
    Some(window[start..end].to_string())
}

async fn reports_endpoints(env: &TestEnvironment, product_id: i64, csrf: &str) {
    let range = format!("from={}&to={}", today(), today());

    // JSON report requires authentication.
    let response = env.anonymous_client.get(env.url(&format!("/api/reports/cost?{}", range))).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // Authenticated JSON report reflects the order placed earlier today.
    let response = env.admin_client.get(env.url(&format!("/api/reports/cost?{}", range))).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let report: Value = response.json().await.unwrap();
    let cost: f64 = report["totals"]["cost"].as_str().unwrap().parse().unwrap();
    let revenue: f64 = report["totals"]["revenue"].as_str().unwrap().parse().unwrap();
    assert!(revenue > 0.0, "revenue should include today's order");
    assert!(cost > 0.0, "cost should include today's order");
    assert!(report["by_product"].as_array().unwrap().iter().any(|row| {
        row["label"].as_str().is_some() && row["quantity"].as_i64().unwrap() >= 2
    }));
    assert!(!report["by_category"].as_array().unwrap().is_empty());
    let _ = product_id;

    // CSV export downloads with the right content type.
    let response = env.admin_client.get(env.url(&format!("/api/reports/cost/csv?{}", range))).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().get("content-type").unwrap().to_str().unwrap().contains("text/csv"));
    assert!(response.headers().get("content-disposition").is_some());
    let csv = body_text(response).await;
    assert!(csv.starts_with("section,label,quantity,cost,revenue,margin"));
    assert!(csv.contains("by_day"));

    // Invalid date range is rejected with 422.
    let response = env.admin_client.get(env.url("/api/reports/cost?from=2026-01-02&to=2026-01-01")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let _ = csrf;
}

/// Customer-supplied data must never be rendered as raw HTML.
async fn xss_is_escaped(env: &TestEnvironment) {
    let payload = "<script>alert('xss')</script>";
    let menu: Value = env.anonymous_client.get(env.url("/api/menu")).send().await.unwrap().json().await.unwrap();
    let product_id = first_available_product_id(&menu);
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": payload,
            "customer_phone": "600123456",
            "pickup_time": future_pickup(),
            "notes": "",
            "items": [{"product_id": product_id, "quantity": 1}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let payload_value: Value = response.json().await.unwrap();
    let order_number = payload_value["order_number"].as_str().unwrap().to_string();

    let response = env.anonymous_client.get(env.url(&format!("/order/{}", order_number))).send().await.unwrap();
    let html = body_text(response).await;
    assert!(!html.contains("<script>alert"), "XSS payload must be escaped");
    assert!(html.contains("&lt;script&gt;"), "escaped payload is present");
}

async fn admin_menu_and_dashboard(env: &TestEnvironment) {
    let response = env.admin_client.get(env.url("/admin")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(body_text(response).await.contains(ADMIN_USERNAME));

    let response = env.admin_client.get(env.url("/admin/dashboard")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(html.contains("kpi-card"), "dashboard renders KPI cards");
    assert!(html.contains("Orders today"));
}

async fn logout_flow(env: &TestEnvironment) {
    let response = env
        .admin_client
        .post(env.url("/admin/logout"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);

    // After logout the private area is again protected.
    let response = env.admin_client.get(env.url("/admin/dashboard")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
}

/// Sanity checks that the look-and-feel assets are served and referenced.
async fn look_and_feel(env: &TestEnvironment) {
    for asset in ["/static/css/base.css", "/static/css/public.css", "/static/css/admin.css"] {
        let response = env.anonymous_client.get(env.url(asset)).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK, "asset {} is served", asset);
        assert!(response.headers().get("content-type").unwrap().to_str().unwrap().contains("text/css"));
    }
    for script in ["/static/js/common.js", "/static/js/cart.js", "/static/js/menu.js", "/static/js/admin.js"] {
        let response = env.anonymous_client.get(env.url(script)).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK, "script {} is served", script);
    }

    // The menu page shell references the design system and the staff link.
    let response = env.anonymous_client.get(env.url("/menu")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(html.contains("/static/css/base.css"));
    assert!(html.contains("/static/js/menu.js"), "menu page loads its script");
    assert!(html.contains("/admin/login"), "staff link is visible");
    assert!(html.contains("viewport"), "responsive viewport meta");

    // Path traversal on static files is blocked.
    let response = env.anonymous_client.get(env.url("/static/../Cargo.toml")).send().await.unwrap();
    assert!(!response.status().is_success() || !body_text(response).await.contains("[package]"));

    // Unknown pages return the styled 404.
    let response = env.anonymous_client.get(env.url("/definitely-not-a-page")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let html = body_text(response).await;
    assert!(html.contains("base.css"), "error page uses the design system");
}
// ============================================================ extra coverage

/// HTTP method discipline: wrong methods on known paths must not succeed.
#[tokio::test]
async fn wrong_http_methods_are_rejected() {
    let env = TestEnvironment::start().await;
    wait_for_health(&env.base_url).await;

    // POST to a GET-only page path.
    let response = env
        .anonymous_client
        .post(env.url("/api/menu"))
        .send()
        .await
        .unwrap();
    assert!(
        response.status().as_u16() >= 400,
        "POST /api/menu must not succeed, got {}",
        response.status()
    );

    // GET on the order-creation API.
    let response = env.anonymous_client.get(env.url("/api/orders")).send().await.unwrap();
    assert!(
        response.status().as_u16() >= 400,
        "GET /api/orders must not succeed, got {}",
        response.status()
    );

    // DELETE on the admin orders page.
    let response = env
        .anonymous_client
        .delete(env.url("/admin/orders"))
        .send()
        .await
        .unwrap();
    assert!(response.status().as_u16() >= 400);
}

/// Order quantity edge cases: zero, negative and huge quantities are refused.
#[tokio::test]
async fn order_quantity_edge_cases() {
    let env = TestEnvironment::start().await;
    let menu: Value = env.anonymous_client.get(env.url("/api/menu")).send().await.unwrap().json().await.unwrap();
    let product_id = first_available_product_id(&menu);

    for quantity in [0, -1, 10000] {
        let response = env
            .anonymous_client
            .post(env.url("/api/orders"))
            .json(&json!({
                "customer_name": "Quantity Tester",
                "customer_phone": "600123456",
                "pickup_time": future_pickup(),
                "items": [{"product_id": product_id, "quantity": quantity}]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "quantity {} must be rejected",
            quantity
        );
    }
}

/// SQL injection payloads in customer data are stored as inert text.
#[tokio::test]
async fn sql_injection_payloads_are_inert() {
    let env = TestEnvironment::start().await;
    let menu: Value = env.anonymous_client.get(env.url("/api/menu")).send().await.unwrap().json().await.unwrap();
    let product_id = first_available_product_id(&menu);

    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .json(&json!({
            "customer_name": "Robert'); DROP TABLE orders;--",
            "customer_phone": "600123456",
            "pickup_time": future_pickup(),
            "items": [{"product_id": product_id, "quantity": 1}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let payload: Value = response.json().await.unwrap();
    let order_number = payload["order_number"].as_str().unwrap().to_string();

    // The database still works: menu and orders endpoints remain functional.
    let response = env.anonymous_client.get(env.url("/api/menu")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = env.anonymous_client.get(env.url(&format!("/order/{}", order_number))).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

/// Reports reject malformed dates instead of crashing.
#[tokio::test]
async fn reports_reject_malformed_dates() {
    let env = TestEnvironment::start().await;
    login(&env.admin_client, &env.base_url).await;

    for query in ["from=not-a-date&to=2026-01-02", "from=2026-13-45&to=2026-01-02", "from=&to="] {
        let response = env
            .admin_client
            .get(env.url(&format!("/api/reports/cost?{}", query)))
            .send()
            .await
            .unwrap();
        assert!(
            response.status().as_u16() >= 400 && response.status().as_u16() < 500,
            "query {} must be a client error, got {}",
            query,
            response.status()
        );
    }
}

/// Empty body and wrong content type on the order API are client errors.
#[tokio::test]
async fn order_api_rejects_empty_and_non_json_bodies() {
    let env = TestEnvironment::start().await;

    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .body("")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(body_text(response).await.contains("empty"), "empty body is rejected with a clear message");

    // A JSON array is not an order object: still a client error, either 400
    // (parse failure) or 422 (field validation) — never a 5xx.
    let response = env
        .anonymous_client
        .post(env.url("/api/orders"))
        .header("Content-Type", "application/json")
        .body("[]")
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    assert!(
        status == 400 || status == 422,
        "array payload must be a client error (400/422), got {}",
        status
    );
}

/// The home page advertises the staff entrance and the shop navigation.
#[tokio::test]
async fn home_page_links_staff_and_menu() {
    let env = TestEnvironment::start().await;
    let response = env.anonymous_client.get(env.url("/")).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(html.contains("/admin/login"), "home links to the staff login");
    assert!(html.contains("/menu"), "home links to the menu");
    assert!(html.contains("<header") || html.contains("site-header"), "home has a header");
    assert!(html.contains("<footer") || html.contains("site-footer"), "home has a footer");
    assert!(html.contains("Popular dishes"), "home has the popular dishes section");
    assert!(
        html.contains("product-card"),
        "home renders product cards from the database"
    );
    assert!(html.contains("Croquetas"), "featured cards come from seeded menu data");
}

// ====================================================== look and feel per page

/// Every private page must expose its assets with the right content type.
async fn fetch_page(env: &TestEnvironment, client: &Client, path: &str) -> String {
    let response = client.get(env.url(path)).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "page {} must render", path);
    assert!(
        response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("text/html"),
        "page {} is served as HTML",
        path
    );
    body_text(response).await
}

/// Extracts href/src attribute values of <link>, <script> and <img> tags.
fn asset_urls(html: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for attribute in ["href=\"", "src=\""] {
        let mut rest = html;
        while let Some(start) = rest.find(attribute) {
            let from = start + attribute.len();
            let Some(end) = rest[from..].find('"') else { break };
            let value = &rest[from..from + end];
            if value.starts_with("/static/") || value.starts_with("/img/") {
                urls.push(value.to_string());
            }
            rest = &rest[from + end..];
        }
    }
    urls.sort();
    urls.dedup();
    urls
}

/// Looks-and-feel contract for every HTML page, public and private:
///  - valid HTML with a <title> and the viewport meta tag
///  - every <link rel=stylesheet>, <script src> and <img src> answers 200
///    with the right content type and a non-empty body
///  - the stylesheet defines the design system custom properties
///  - the page contains the expected landmarks (header/main/footer)
///  - public pages show the Staff link; the CSS has media queries
#[tokio::test]
async fn every_page_is_fully_styled() {
    let env = TestEnvironment::start().await;

    // Design system tokens live in the shared stylesheet.
    let base_css = env
        .anonymous_client
        .get(env.url("/static/css/base.css"))
        .send()
        .await
        .unwrap();
    assert_eq!(base_css.status(), StatusCode::OK);
    assert!(
        base_css.headers().get("content-type").unwrap().to_str().unwrap().contains("text/css")
    );
    let css = body_text(base_css).await;
    assert!(!css.is_empty(), "stylesheet has content");
    assert!(css.contains(":root"), "design tokens are defined");
    assert!(css.contains("--brand"), "brand colour token exists");
    assert!(css.contains("@media"), "responsive media queries exist");
    assert!(css.contains("prefers-color-scheme"), "dark scheme exists");

    // Public pages.
    for (path, staff_link) in [("/", true), ("/menu", true)] {
        let html = fetch_page(&env, &env.anonymous_client, path).await;
        assert!(html.contains("<title>"), "{} has a title", path);
        assert!(html.contains("viewport"), "{} has the viewport meta", path);
        assert!(html.contains("<header") && html.contains("<main"), "{} has landmarks", path);
        if staff_link {
            assert!(html.contains("/admin/login"), "{} shows the Staff link", path);
        }
        for url in asset_urls(&html) {
            let response = env.anonymous_client.get(env.url(&url)).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "asset {} of {} must exist", url, path);
            let content_type = response.headers().get("content-type").unwrap().to_str().unwrap().to_string();
            let body = response.text().await.unwrap();
            assert!(!body.is_empty(), "asset {} is non-empty", url);
            if url.ends_with(".css") {
                assert!(content_type.contains("text/css"), "asset {} is text/css", url);
            } else if url.ends_with(".js") {
                assert!(content_type.contains("javascript"), "asset {} is JavaScript", url);
            }
        }
    }

    // Private pages (authenticated).
    login(&env.admin_client, &env.base_url).await;
    for path in ["/admin", "/admin/orders", "/admin/reports", "/admin/dashboard", "/admin/products", "/admin/categories"] {
        let html = fetch_page(&env, &env.admin_client, path).await;
        assert!(html.contains("<title>"), "{} has a title", path);
        assert!(html.contains("viewport"), "{} has the viewport meta", path);
        assert!(
            html.contains("<main") || html.contains("admin-main"),
            "{} has a main landmark",
            path
        );
        assert!(
            html.contains("/admin/login") || html.contains("Logout") || html.contains("logout"),
            "{} offers logout or links the private area",
            path
        );
        for url in asset_urls(&html) {
            let response = env.admin_client.get(env.url(&url)).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "asset {} of {} must exist", url, path);
            assert!(!response.text().await.unwrap().is_empty(), "asset {} is non-empty", url);
        }
    }

    // The login page is public and fully styled too.
    let html = fetch_page(&env, &env.anonymous_client, "/admin/login").await;
    assert!(html.contains("<title>"), "login has a title");
    assert!(html.contains("viewport"), "login has the viewport meta");
    assert!(html.contains("field-input"), "login form uses the design system");
}
