//! HTTP server setup and routing.
//!
//! This module starts the HTTP server and routes requests to appropriate handlers.

use std::io::Cursor;
use std::sync::Arc;

use tiny_http::{Header, Method, Request, Response, Server};
use tracing::instrument;

use crate::context::AppState;
use crate::handlers::private;
use crate::handlers::public;
use crate::handlers::static_files;

/// Run the HTTP server.
///
/// This function blocks and runs the server until it receives a shutdown signal.
#[instrument(skip(app_state), fields(addr = %app_state.config.listen_address))]
pub fn run(app_state: Arc<AppState>) -> Result<(), Box<dyn std::error::Error>> {
    tracing::info!("Starting HTTP server...");

    let server = match Server::http(&app_state.config.listen_address) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("Failed to start server: {}", e);
            return Err(format!("Failed to start server: {}", e).into());
        }
    };
    tracing::info!("Server listening on {}", app_state.config.listen_address);

    for request in server.incoming_requests() {
        handle_request(request, Arc::clone(&app_state));
    }

    Ok(())
}

/// Handle an incoming HTTP request.
#[instrument(skip(app_state), fields(method = %request.method(), path = request.url()))]
fn handle_request(mut request: Request, app_state: Arc<AppState>) {
    // Log request
    let method = request.method();
    let url = request.url().to_string();
    
    tracing::debug!(
        "Receiving request: {} {}",
        method,
        url
    );

    // Route request - we clone the request for handlers that need to read it
    match (method, url.as_str()) {
        // Health check endpoint
        (Method::Get, "/health") => {
            let response = health_check();
            _ = request.respond(response);
        },

        // Static files
        (Method::Get, path) if path.starts_with("/static/") => {
            let response = static_files::serve_static(path, &app_state);
            _ = request.respond(response);
        }

        // Public area routes
        (Method::Get, "/") => {
            let response = public::index(&app_state);
            _ = request.respond(response);
        }
        (Method::Get, "/menu") => {
            let response = public::menu(&app_state);
            _ = request.respond(response);
        }
        (Method::Get, "/cart") => {
            let response = public::cart(&app_state, &request);
            _ = request.respond(response);
        }
        (Method::Get, "/checkout") => {
            let response = public::checkout(&app_state, &request);
            _ = request.respond(response);
        }
        (Method::Post, "/order") => {
            let response = public::create_order(&app_state, &mut request);
            _ = request.respond(response);
        }
        (Method::Get, path) if path.starts_with("/order/") => {
            if let Some(order_number) = path.strip_prefix("/order/") {
                let response = public::order_confirmation(&app_state, &request, order_number);
                _ = request.respond(response);
            } else {
                let response = html_response(404, "Not Found", "Order not found");
                _ = request.respond(response);
            }
        }

        // Private area routes
        (Method::Get, "/admin") => {
            let response = private::admin_dashboard(&app_state, &request);
            _ = request.respond(response);
        }
        (Method::Get, "/admin/login") => {
            let response = private::login_page(&app_state);
            _ = request.respond(response);
        }
        (Method::Post, "/admin/login") => {
            let response = private::login(&app_state, &mut request);
            _ = request.respond(response);
        }
        (Method::Post, "/admin/logout") => {
            let response = private::logout(&app_state, &request);
            _ = request.respond(response);
        }
        (Method::Get, "/admin/orders") => {
            let response = private::orders_list(&app_state, &request);
            _ = request.respond(response);
        }
        (Method::Get, path) if path.starts_with("/admin/orders/") => {
            if let Some(order_id) = path.strip_prefix("/admin/orders/").and_then(|s| s.split('/').next()) {
                let response = private::order_detail(&app_state, &request, order_id);
                _ = request.respond(response);
            } else {
                let response = html_response(404, "Not Found", "Order not found");
                _ = request.respond(response);
            }
        }
        (Method::Post, path) if path.starts_with("/admin/orders/") => {
            if let Some(order_id) = path.strip_prefix("/admin/orders/").and_then(|s| s.split('/').next()) {
                let response = private::update_order_status(&app_state, &mut request, order_id);
                _ = request.respond(response);
            } else {
                let response = html_response(400, "Bad Request", "Invalid order ID");
                _ = request.respond(response);
            }
        }
        (Method::Get, "/admin/reports") => {
            let response = private::reports(&app_state, &request);
            _ = request.respond(response);
        }
        (Method::Post, "/admin/reports") => {
            let response = private::reports_post(&app_state, &mut request);
            _ = request.respond(response);
        }
        (Method::Get, path) if path.starts_with("/admin/reports/") => {
            if let Some(report_type) = path.strip_prefix("/admin/reports/") {
                let response = private::report_download(&app_state, &request, report_type);
                _ = request.respond(response);
            } else {
                let response = html_response(404, "Not Found", "Report not found");
                _ = request.respond(response);
            }
        }

        // 404 for undefined routes
        _ => {
            let response = html_response(404, "Not Found", "The requested resource was not found");
            _ = request.respond(response);
        }
    }

    tracing::debug!("Response sent");
}

/// Health check endpoint.
fn health_check() -> Response<Cursor<Vec<u8>>> {
    let body = r#"{"status":"ok","service":"tapeo"}"#;
    Response::new(
        tiny_http::StatusCode(200),
        vec![Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()],
        Cursor::new(body.as_bytes().to_vec()),
        Some(body.len()),
        None,
    )
}

/// Create an HTML response.
fn html_response(status: u16, title: &str, body: &str) -> Response<Cursor<Vec<u8>>> {
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{}</title>
</head>
<body>
    <h1>{}</h1>
    <p>{}</p>
</body>
</html>"#,
        title, title, body
    );

    Response::new(
        tiny_http::StatusCode(status),
        vec![Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap()],
        Cursor::new(html.as_bytes().to_vec()),
        Some(html.len()),
        None,
    )
}

/// Create a JSON response.
#[allow(dead_code)]
fn json_response<T: serde::Serialize>(status: u16, data: &T) -> Response<Cursor<Vec<u8>>> {
    let body = serde_json::to_string_pretty(data).unwrap_or_default();
    Response::new(
        tiny_http::StatusCode(status),
        vec![Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()],
        Cursor::new(body.as_bytes().to_vec()),
        Some(body.len()),
        None,
    )
}
