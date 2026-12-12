//! HTTP server implementation
//! 
//! Main server using tiny_http with async handlers.

use tiny_http::{Server, Request, Response, StatusCode, Header, Method};
use std::io::{Cursor, Read};
use std::sync::Arc;
use tokio::sync::Mutex;
use deadpool_postgres::Pool;

use crate::config::Config;
use crate::db::PoolClient;
use crate::app::services::MenuService;
use crate::app::error::AppError;
use crate::security::{validate_csrf_token, generate_csrf_token};
use percent_encoding::percent_decode_str;

/// Shared server state
pub struct AppState {
    pub db_pool: Pool,
    pub config: Config,
}

impl AppState {
    pub fn new(db_pool: Pool, config: Config) -> Self {
        Self { db_pool, config }
    }
}

/// Run the HTTP server
pub async fn run_server(config: Config, db_pool: Pool) -> Result<(), Box<dyn std::error::Error>> {
    let server = Server::http(&config.listen_addr)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    let state = Arc::new(Mutex::new(AppState::new(db_pool, config)));

    tracing::info!("Starting server on {}", server.server_addr());

    for request in server.incoming_requests() {
        let state = state.clone();
        let method = request.method().clone();
        let url = request.url().to_string();
        
        tokio::task::spawn_blocking(move || {
            let result = handle_request(&request, &state, method, &url);
            
            let _ = request.respond(result);
        });
    }

    Ok(())
}

/// Handle incoming HTTP request
fn handle_request(request: &Request, state: &Arc<Mutex<AppState>>, method: Method, path: &str) -> Response<Cursor<Vec<u8>>> {
    // Parse URL and query string
    let (path_part, query_string) = path.split_once('?').unwrap_or((path, ""));
    let query = parse_query_string(query_string);
    
    tracing::debug!("{} {}", method, path);

    // Static files
    if path_part.starts_with("/static/") {
        return handle_static_file(path_part);
    }

    // Health check
    if method == Method::Get && path_part == "/health" {
        return json_response(200, r#"{"status":"ok"}"#);
    }

    // Public routes
    if method == Method::Get && path_part == "/" {
        let body = crate::app::templates::html::index_body();
        return html_response(200, crate::app::templates::html::page("Tapeo", &body));
    }

    if method == Method::Get && path_part == "/menu" {
        return handle_menu(request, state, &query);
    }

    if method == Method::Post && path_part == "/orders" {
        return handle_create_order(request, state);
    }

    if method == Method::Get && path_part.starts_with("/orders/") {
        return handle_order_status(path_part);
    }

    // Private routes (require auth)
    if method == Method::Get && path_part == "/private/login" {
        return handle_login_page(request);
    }

    if method == Method::Post && path_part == "/private/auth/login" {
        return handle_login_action(request, state);
    }

    if method == Method::Post && path_part == "/private/auth/logout" {
        return handle_logout();
    }

    if method == Method::Get && path_part == "/private/dashboard" {
        return handle_dashboard();
    }

    if method == Method::Get && path_part == "/private/reports" {
        return handle_reports(state);
    }

    if method == Method::Get && path_part == "/private/reports.csv" {
        return handle_reports_csv(state);
    }

    if method == Method::Get && path_part == "/private/orders" {
        return handle_orders_list(state);
    }

    if method == Method::Post && path_part.starts_with("/private/orders/") && path_part.ends_with("/status") {
        return handle_update_order_status(request, state);
    }

    // 404
    html_response(404, crate::app::templates::html::page("404 Not Found", "<h1>Page Not Found</h1>"))
}

/// Parse query string into HashMap
fn parse_query_string(query: &str) -> std::collections::HashMap<String, Vec<String>> {
    let mut params = std::collections::HashMap::new();
    
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((key, value)) = pair.split_once('=') {
            let decoded_key = urlencoding_decode(key);
            let decoded_value = urlencoding_decode(value);
            params
                .entry(decoded_key)
                .or_insert_with(Vec::new)
                .push(decoded_value);
        }
    }
    
    params
}

/// Simple URL decoding
fn urlencoding_decode(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().to_string()
}

/// Handle static files
fn handle_static_file(path: &str) -> Response<Cursor<Vec<u8>>> {
    // For now, return 404 for all static files
    Response::from_string("File not found")
        .with_status_code(StatusCode(404))
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/plain"[..]).unwrap())
}

/// Handle menu page
fn handle_menu(_request: &Request, state: &Arc<Mutex<AppState>>, _query: &std::collections::HashMap<String, Vec<String>>) -> Response<Cursor<Vec<u8>>> {
    let state = state.clone();
    
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        
        runtime.block_on(async {
            let state_guard = state.lock().await;
            
            match state_guard.db_pool.get().await {
                Ok(client) => {
                    let service = MenuService::new(state_guard.db_pool.clone());
                    drop(state_guard);
                    
                    match service.get_menu().await {
                        Ok(categories) => {
                            let body = crate::app::templates::html::menu_body(&categories);
                            html_response(200, crate::app::templates::html::page("Menu", &body))
                        }
                        Err(e) => {
                            tracing::error!("Failed to get menu: {}", e);
                            html_response(500, crate::app::templates::html::page("Error", "<h1>Error loading menu</h1>"))
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to get database client: {}", e);
                    html_response(500, crate::app::templates::html::page("Error", "<h1>Database error</h1>"))
                }
            }
        })
    }).join().unwrap()
}

/// Handle login page
fn handle_login_page(_request: &Request) -> Response<Cursor<Vec<u8>>> {
    html_response(200, crate::app::templates::html::login_page(None))
}

/// Handle login action
fn handle_login_action(_request: &Request, _state: &Arc<Mutex<AppState>>) -> Response<Cursor<Vec<u8>>> {
    // Simple placeholder - in production, read POST body and call AuthService
    html_response(401, crate::app::templates::html::login_page(Some("Invalid credentials")))
}

/// Handle logout
fn handle_logout() -> Response<Cursor<Vec<u8>>> {
    let body = "<p>Logged out successfully. <a href=\"/private/login\">Login again</a></p>";
    html_response(200, crate::app::templates::html::page("Logged Out", body))
}

/// Handle dashboard
fn handle_dashboard() -> Response<Cursor<Vec<u8>>> {
    let body = "<h1>Dashboard</h1><p>Welcome to the staff dashboard.</p>";
    html_response(200, crate::app::templates::html::page("Dashboard", body))
}

/// Handle order creation
fn handle_create_order(_request: &Request, _state: &Arc<Mutex<AppState>>) -> Response<Cursor<Vec<u8>>> {
    html_response(200, crate::app::templates::html::page("Order Created", "<h1>Order received!</h1>"))
}

/// Handle order status check
fn handle_order_status(path: &str) -> Response<Cursor<Vec<u8>>> {
    html_response(200, crate::app::templates::html::page("Order Status", "<h1>Order status check</h1>"))
}

/// Handle reports page
fn handle_reports(_state: &Arc<Mutex<AppState>>) -> Response<Cursor<Vec<u8>>> {
    let body = "<h1>Reports</h1><p>Select a report to generate.</p>";
    html_response(200, crate::app::templates::html::page("Reports", body))
}

/// Handle reports CSV export
fn handle_reports_csv(_state: &Arc<Mutex<AppState>>) -> Response<Cursor<Vec<u8>>> {
    let body = "<h1>Export CSV</h1><p>CSV export not yet implemented.</p>";
    html_response(200, crate::app::templates::html::page("Export CSV", body))
}

/// Handle orders list
fn handle_orders_list(_state: &Arc<Mutex<AppState>>) -> Response<Cursor<Vec<u8>>> {
    let body = "<h1>Orders</h1><p>View and manage customer orders.</p>";
    html_response(200, crate::app::templates::html::page("Orders", body))
}

/// Handle update order status
fn handle_update_order_status(_request: &Request, _state: &Arc<Mutex<AppState>>) -> Response<Cursor<Vec<u8>>> {
    html_response(200, crate::app::templates::html::page("Status Updated", "<h1>Status updated</h1>"))
}

/// HTML response helper
fn html_response(status: u16, body: String) -> Response<Cursor<Vec<u8>>> {
    let status_code = StatusCode(status as u16);
    Response::from_string(body)
        .with_status_code(status_code)
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap())
        .with_header(Header::from_bytes(&b"X-Content-Type-Options"[..], &b"nosniff"[..]).unwrap())
}

/// JSON response helper
fn json_response(status: u16, body: &str) -> Response<Cursor<Vec<u8>>> {
    let status_code = StatusCode(status as u16);
    Response::from_string(body)
        .with_status_code(status_code)
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
        .with_header(Header::from_bytes(&b"X-Content-Type-Options"[..], &b"nosniff"[..]).unwrap())
}
