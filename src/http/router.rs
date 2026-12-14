//! Simple router for HTTP requests

use tiny_http::Method;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum Route {
    Index,
    Menu,
    Cart,
    SubmitOrder,
    Confirmation(String),
    ApiHealth,
    ApiProducts,
    ApiCart,
    AdminLogin,
    AdminLogout,
    AdminDashboard,
    AdminOrders,
    AdminReports,
    AdminCsvExport,
    AdminUpdateStatus,
    Static(String),
    NotFound,
}

impl Route {
    pub fn parse(url: &str, method: &Method) -> Self {
        let url = url.split('?').next().unwrap_or(url);
        let url = url.trim_end_matches('/');
        let parts: Vec<&str> = url.trim_start_matches('/').split('/').collect();

        // Handle POST vs GET for some routes
        match method {
            Method::Post => {
                if parts.len() == 1 && parts[0] == "submit-order" {
                    return Route::SubmitOrder;
                }
                if parts.len() == 2 && parts[0] == "admin" && parts[1] == "login" {
                    return Route::AdminLogin;
                }
                if parts.len() == 2 && parts[0] == "admin" && parts[1] == "update-status" {
                    return Route::AdminUpdateStatus;
                }
            }
            Method::Get => {
                if parts.len() == 1 && parts[0] == "logout" {
                    return Route::AdminLogout;
                }
            }
            _ => {}
        }

        match parts.as_slice() {
            [] | [""] => Route::Index,
            ["menu"] => Route::Menu,
            ["cart"] => Route::Cart,
            ["order", id] => {
                Route::Confirmation(id.to_string())
            }
            ["health"] => Route::ApiHealth,
            ["api", "products"] => Route::ApiProducts,
            ["api", "cart"] => Route::ApiCart,
            ["admin"] => Route::AdminDashboard,
            ["admin", "login"] => Route::AdminLogin,
            ["admin", "orders"] => Route::AdminOrders,
            ["admin", "reports"] => Route::AdminReports,
            ["admin", "export.csv"] => Route::AdminCsvExport,
            ["admin", "update-status"] => Route::AdminUpdateStatus,
            ["static", rest @ ..] => {
                Route::Static(rest.join("/"))
            }
            _ => Route::NotFound,
        }
    }
}

pub fn parse_query_string(query: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    for pair in query.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            params.insert(
                key.to_string(),
                url_decode(value),
            );
        }
    }
    params
}

fn url_decode(input: &str) -> String {
    let mut result = String::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    result.push(byte as char);
                    i += 3;
                    continue;
                }
            }
        }
        if bytes[i] == b'+' {
            result.push(' ');
        } else {
            result.push(bytes[i] as char);
        }
        i += 1;
    }

    result
}
