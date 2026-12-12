//! Private area handlers.
//!
//! These handlers serve the authenticated staff area:
//! order management, reports, and customer data.

use std::collections::HashMap;
use std::io::Cursor;
use std::str::FromStr;
use std::sync::Arc;

use chrono::{Datelike, Utc};
use tiny_http::{Header, Request, Response};
use tracing;

use crate::context::AppState;
use crate::middleware::{
    create_auth_cookie, create_session, get_authenticated_user, AuthResult,
};
use crate::middleware::csrf::{extract_csrf_from_body, extract_csrf_from_headers, validate_csrf_token};
use crate::models::{Order, OrderItem, OrderStatus};
use crate::utils::html_escape;

/// Database connection pool type alias
type DbPool = r2d2::Pool<r2d2_postgres::PostgresConnectionManager<tokio_postgres::NoTls>>;

/// Admin dashboard - requires authentication.
pub fn admin_dashboard(app_state: &Arc<AppState>, request: &Request) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {
            // Get recent orders count
            let recent_orders = match get_recent_orders_count(&app_state.db_pool) {
                Ok(count) => count,
                Err(_) => 0,
            };
            
            let html = format!(
                r#"<h2>Dashboard</h2>
<p>Welcome to Tapeo Admin.</p>
<div class="dashboard-links">
    <a href="/admin/orders" class="card">
        <h3>Orders</h3>
        <p>View and manage orders</p>
    </a>
    <a href="/admin/reports" class="card">
        <h3>Reports</h3>
        <p>View cost and revenue reports</p>
    </a>
</div>
<div class="dashboard-stats">
    <div class="stat-card">
        <h4>Recent Orders</h4>
        <p class="stat-number">{}</p>
    </div>
</div>"#,
                recent_orders
            );
            
            html_response(200, "Dashboard - Tapeo Admin", &html)
        }
        AuthResult::Unauthenticated | AuthResult::InvalidSession => {
            html_response_redirect(302, "/admin/login", "Unauthorized", "Please log in")
        }
        AuthResult::InternalError(e) => {
            tracing::error!("Auth error: {}", e);
            html_response(500, "Error", "Internal server error")
        }
    }
}

/// Login page.
pub fn login_page(_app_state: &Arc<AppState>) -> Response<Cursor<Vec<u8>>> {
    let csrf_token = crate::middleware::generate_csrf_token();
    
    let csrf_input = format!(
        r#"<input type="hidden" name="_csrf_token" value="{}">"#,
        html_escape(&csrf_token)
    );
    
    html_response(200, "Login - Tapeo Admin",
        &format!(r#"<h2>Staff Login</h2>
<form action="/admin/login" method="post" class="login-form">
    {}
    <div class="form-group">
        <label for="username">Username *</label>
        <input type="text" id="username" name="username" required autocomplete="username">
    </div>
    <div class="form-group">
        <label for="password">Password *</label>
        <input type="password" id="password" name="password" required autocomplete="current-password">
    </div>
    <button type="submit" class="btn">Log In</button>
</form>
<p><a href="/">Back to Menu</a></p>"#, csrf_input)
    )
}

/// Process login.
pub fn login(app_state: &Arc<AppState>, request: &mut Request) -> Response<Cursor<Vec<u8>>> {
    let body_len = request
        .headers()
        .iter()
        .find(|h| h.field.as_str() == "Content-Length")
        .and_then(|h| h.value.as_str().parse::<usize>().ok())
        .unwrap_or(0);
    
    let mut body = vec![0u8; body_len];
    let _ = request.as_reader().read(&mut body);
    
    let form_data = parse_form_data(&body);
    
    let username = form_data.get("username").map(|s| s.as_str()).unwrap_or("");
    let password = form_data.get("password").map(|s| s.as_str()).unwrap_or("");
    
    // Validate CSRF
    let csrf_header = extract_csrf_from_headers(&request);
    let csrf_body = extract_csrf_from_body(&body);
    let csrf_expected = form_data.get("_csrf_token").cloned();
    
    let csrf_valid = csrf_header
        .as_ref()
        .or(csrf_body.as_ref())
        .or(csrf_expected.as_ref())
        .map(|token| validate_csrf_token(Some(token), token))
        .unwrap_or(false);
    
    if !csrf_valid {
        return html_response(403, "Forbidden", "Invalid CSRF token");
    }
    
    match authenticate_user(&app_state.db_pool, username, password) {
        Ok(Some(user)) => {
            match create_session(user.id, &app_state.db_pool) {
                Ok(token) => {
                    let signature = crate::utils::sign_session(&token, &app_state.session_secret);
                    let cookie = create_auth_cookie(&token, &signature, false);
                    
                    let html = format!(r#"
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Redirecting</title>
    <meta http-equiv="refresh" content="0;url=/admin">
</head>
<body>
    <p>Logging in...</p>
    <p><a href="/admin">Continue</a></p>
</body>
</html>
"#);

                    let response = Response::new(
                        tiny_http::StatusCode(303),
                        vec![
                            Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap(),
                            Header::from_bytes(&b"Location"[..], b"/admin").unwrap(),
                            Header::from_bytes(&b"Set-Cookie"[..], cookie.as_bytes()).unwrap(),
                        ],
                        Cursor::new(html.clone().into_bytes()),
                        Some(html.len()),
                        None,
                    );
                    
                    return response;
                }
                Err(e) => {
                    tracing::error!("Failed to create session: {}", e);
                    return html_response(500, "Error", "Failed to create session");
                }
            }
        }
        Ok(None) => {
            html_response(401, "Login Failed",
                r#"<h2>Login Failed</h2>
<p>Invalid username or password.</p>
<p><a href="/admin/login">Try again</a></p>
"#
            )
        }
        Err(e) => {
            tracing::error!("Auth error: {}", e);
            html_response(500, "Error", "Internal server error")
        }
    }
}

/// Logout.
pub fn logout(_app_state: &Arc<AppState>, _request: &Request) -> Response<Cursor<Vec<u8>>> {
    let clear_cookie = "session=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; SameSite=Strict";
    
    html_response_redirect_with_cookie(
        302, 
        "/admin/login", 
        clear_cookie,
        "Logging out...",
    )
}

/// Orders list.
pub fn orders_list(app_state: &Arc<AppState>, request: &Request) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {}
        AuthResult::Unauthenticated | AuthResult::InvalidSession => {
            return html_response_redirect(302, "/admin/login", "Unauthorized", "Please log in");
        }
        AuthResult::InternalError(e) => {
            tracing::error!("Auth error: {}", e);
            return html_response(500, "Error", "Internal server error");
        }
    }
    
    match get_all_orders(&app_state.db_pool) {
        Ok(orders) => {
            let html = render_orders_list(orders);
            html_response(200, "Orders - Tapeo Admin", &html)
        }
        Err(e) => {
            tracing::error!("Failed to load orders: {}", e);
            html_response(500, "Error", "Failed to load orders")
        }
    }
}

/// Order detail page.
pub fn order_detail(app_state: &Arc<AppState>, request: &Request, order_id: &str) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {}
        AuthResult::Unauthenticated | AuthResult::InvalidSession => {
            return html_response_redirect(302, "/admin/login", "Unauthorized", "Please log in");
        }
        AuthResult::InternalError(e) => {
            tracing::error!("Auth error: {}", e);
            return html_response(500, "Error", "Internal server error");
        }
    }
    
    let id: i64 = match order_id.parse() {
        Ok(id) => id,
        Err(_) => return html_response(400, "Bad Request", "Invalid order ID"),
    };
    
    match get_order_by_id(&app_state.db_pool, id) {
        Ok(Some((order, items))) => {
            let csrf_token = crate::middleware::generate_csrf_token();
            let html = render_order_detail(&order, &items, &csrf_token);
            html_response(200, "Order Details - Tapeo Admin", &html)
        }
        Ok(None) => html_response(404, "Not Found", "Order not found"),
        Err(e) => {
            tracing::error!("Failed to load order: {}", e);
            html_response(500, "Error", "Failed to load order")
        }
    }
}

/// Update order status.
pub fn update_order_status(
    app_state: &Arc<AppState>, 
    request: &mut Request, 
    order_id: &str
) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {}
        _ => return html_response(403, "Forbidden", "Unauthorized"),
    }
    
    let id: i64 = match order_id.parse() {
        Ok(id) => id,
        Err(_) => return html_response(400, "Bad Request", "Invalid order ID"),
    };
    
    let body_len = request
        .headers()
        .iter()
        .find(|h| h.field.as_str() == "Content-Length")
        .and_then(|h| h.value.as_str().parse::<usize>().ok())
        .unwrap_or(0);
    
    let mut body = vec![0u8; body_len];
    let _ = request.as_reader().read(&mut body);
    
    let form_data = parse_form_data(&body);
    let new_status_str = form_data.get("status").map(|s| s.as_str()).unwrap_or("");
    
    let new_status = match OrderStatus::from_str(new_status_str) {
        Some(s) => s,
        None => return html_response(400, "Bad Request", "Invalid status"),
    };
    
    match update_status_in_db(&app_state.db_pool, id, &new_status) {
        Ok(()) => {
            html_response_redirect(303, &format!("/admin/orders/{}", id), "Status updated", "Redirecting...")
        }
        Err(e) => {
            tracing::error!("Failed to update status: {}", e);
            html_response(500, "Error", "Failed to update order status")
        }
    }
}

/// Reports page (form).
pub fn reports(app_state: &Arc<AppState>, request: &Request) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {}
        AuthResult::Unauthenticated | AuthResult::InvalidSession => {
            return html_response_redirect(302, "/admin/login", "Unauthorized", "Please log in");
        }
        AuthResult::InternalError(e) => {
            tracing::error!("Auth error: {}", e);
            return html_response(500, "Error", "Internal server error");
        }
    }
    
    let csrf_token = crate::middleware::generate_csrf_token();
    let html = render_reports_form(&csrf_token);
    html_response(200, "Reports - Tapeo Admin", &html)
}

/// Reports submission.
pub fn reports_post(app_state: &Arc<AppState>, request: &mut Request) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {}
        _ => return html_response(403, "Forbidden", "Unauthorized"),
    }
    
    let body_len = request
        .headers()
        .iter()
        .find(|h| h.field.as_str() == "Content-Length")
        .and_then(|h| h.value.as_str().parse::<usize>().ok())
        .unwrap_or(0);
    
    let mut body = vec![0u8; body_len];
    let _ = request.as_reader().read(&mut body);
    
    let form_data = parse_form_data(&body);
    
    let start_date_str = form_data.get("start_date").map(|s| s.as_str()).unwrap_or("");
    let end_date_str = form_data.get("end_date").map(|s| s.as_str()).unwrap_or("");
    let report_type = form_data.get("report_type").map(|s| s.as_str()).unwrap_or("by_day");
    
    // Parse dates
    let start_date = match parse_date(start_date_str) {
        Some(d) => d,
        None => return html_response(400, "Bad Request", "Invalid start date"),
    };
    
    let end_date = match parse_date(end_date_str) {
        Some(d) => d,
        None => return html_response(400, "Bad Request", "Invalid end date"),
    };
    
    // Generate report
    match generate_report(&app_state.db_pool, &start_date, &end_date, report_type) {
        Ok(report_rows) => {
            let html = render_report_result(report_rows, start_date, end_date, report_type);
            html_response(200, "Report - Tapeo Admin", &html)
        }
        Err(e) => {
            tracing::error!("Failed to generate report: {}", e);
            html_response(500, "Error", "Failed to generate report")
        }
    }
}

/// Download report as CSV.
pub fn report_download(app_state: &Arc<AppState>, request: &Request, report_type: &str) -> Response<Cursor<Vec<u8>>> {
    match get_authenticated_user(request, app_state) {
        AuthResult::Authenticated(_) => {}
        _ => return html_response(403, "Forbidden", "Unauthorized"),
    }
    
    // Parse report type
    let (report_type_name, date_range) = match parse_report_type(report_type) {
        Some((t, r)) => (t, r),
        None => return html_response(400, "Bad Request", "Invalid report type"),
    };
    
    let (start_date, end_date) = date_range;
    
    match generate_report(&app_state.db_pool, &start_date, &end_date, &report_type_name) {
        Ok(report_rows) => {
            let csv = report_rows_to_csv(&report_rows);
            
            let filename = format!("tapeo_report_{}_{}.csv", report_type_name, 
                start_date.format("%Y%m%d"));
            
            Response::new(
                tiny_http::StatusCode(200),
                vec![
                    Header::from_bytes(&b"Content-Type"[..], b"text/csv").unwrap(),
                    Header::from_bytes(&b"Content-Disposition"[..], 
                        format!("attachment; filename=\"{}\"", filename).as_bytes()).unwrap(),
                ],
                Cursor::new(csv.as_bytes().to_vec()),
                Some(csv.len()),
                None,
            )
        }
        Err(e) => {
            tracing::error!("Failed to generate CSV report: {}", e);
            html_response(500, "Error", "Failed to generate report")
        }
    }
}

// -----------------------------------------------------------------------------
// Helper functions
// -----------------------------------------------------------------------------

fn parse_form_data(body: &[u8]) -> HashMap<String, String> {
    let body_str = String::from_utf8_lossy(body);
    let mut map = HashMap::new();
    
    for pair in body_str.split('&') {
        let parts: Vec<&str> = pair.splitn(2, '=').collect();
        if parts.len() == 2 {
            let key = urldecode(parts[0]);
            let value = urldecode(parts[1]);
            map.insert(key, value);
        }
    }
    
    map
}

fn urldecode(s: &str) -> String {
    let s = s.replace('+', " ");
    let mut result = String::new();
    let parts: Vec<&str> = s.split('%').collect();
    
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            result.push_str(part);
        } else if part.len() >= 2 {
            match u8::from_str_radix(&part[..2], 16) {
                Ok(byte) => {
                    let rest = &part[2..];
                    result.push(byte as char);
                    result.push_str(rest);
                }
                Err(_) => {
                    result.push('%');
                    result.push_str(part);
                }
            }
        } else {
            result.push('%');
            result.push_str(part);
        }
    }
    
    result
}

fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    // Parse YYYY-MM-DD format
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() == 3 {
        if let (Ok(year), Ok(month), Ok(day)) = (
            parts[0].parse::<i32>(),
            parts[1].parse::<u32>(),
            parts[2].parse::<u32>(),
        ) {
            return chrono::NaiveDate::from_ymd_opt(year, month, day);
        }
    }
    None
}

fn parse_report_type(s: &str) -> Option<(String, (chrono::NaiveDate, chrono::NaiveDate))> {
    let report_type = match s {
        "by_day" => "by_day".to_string(),
        "by_product" => "by_product".to_string(),
        "by_category" => "by_category".to_string(),
        _ => return None,
    };
    
    // For now, use last 7 days as default date range
    let end_date = chrono::NaiveDate::from_ymd_opt(
        Utc::now().year(), 
        Utc::now().month(), 
        Utc::now().day()
    )?;
    let start_date = end_date - chrono::Duration::days(7);
    
    Some((report_type, (start_date, end_date)))
}

fn authenticate_user(
    pool: &DbPool,
    username: &str,
    password: &str,
) -> Result<Option<crate::models::User>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let user_row = conn.query_opt(
        "SELECT id, username, password_hash, created_at, last_login 
         FROM users WHERE username = $1",
        &[&username],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    match user_row {
        Some(row) => {
            let user = crate::models::User::from_row(&row);
            
            if user.verify_password(password).is_ok() {
                Ok(Some(user))
            } else {
                Ok(None)
            }
        }
        None => Ok(None),
    }
}

fn html_response(status: u16, title: &str, body: &str) -> Response<Cursor<Vec<u8>>> {
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{}</title>
    <link rel="stylesheet" href="/static/css/style.css">
</head>
<body>
    <header>
        <h1><a href="/admin">Tapeo Admin</a></h1>
        <nav>
            <a href="/admin">Dashboard</a>
            <a href="/admin/orders">Orders</a>
            <a href="/admin/reports">Reports</a>
            <a href="/admin/logout">Logout</a>
        </nav>
    </header>
    <main>{}</main>
    <footer>
        <p>&copy; {} Tapeo. All rights reserved.</p>
    </footer>
</body>
</html>"#,
        title, body, Utc::now().year()
    );

    Response::new(
        tiny_http::StatusCode(status),
        vec![Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap()],
        Cursor::new(html.clone().into_bytes()),
        Some(html.len()),
        None,
    )
}

fn html_response_redirect(status: u16, location: &str, _title: &str, message: &str) -> Response<Cursor<Vec<u8>>> {
    html_response_redirect_with_cookie(status, location, "", message)
}

fn html_response_redirect_with_cookie(status: u16, location: &str, extra_cookie: &str, message: &str) -> Response<Cursor<Vec<u8>>> {
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta http-equiv="refresh" content="0;url={location}">
    <title>Redirecting</title>
</head>
<body>
    <p>{message}</p>
</body>
</html>"#,
        location = location,
        message = message
    );

    let mut headers = vec![
        Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap(),
        Header::from_bytes(&b"Location"[..], location.as_bytes()).unwrap(),
    ];
    
    if !extra_cookie.is_empty() {
        headers.push(Header::from_bytes(&b"Set-Cookie"[..], extra_cookie.as_bytes()).unwrap());
    }

    Response::new(
        tiny_http::StatusCode(status),
        headers,
        Cursor::new(html.clone().into_bytes()),
        Some(html.len()),
        None,
    )
}

// -----------------------------------------------------------------------------
// Database functions
// -----------------------------------------------------------------------------

fn get_all_orders(pool: &DbPool) -> Result<Vec<Order>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let rows = conn.query(
        "SELECT id, order_number, customer_name, customer_phone, pickup_time, 
                notes, status, created_at, updated_at
         FROM orders 
         ORDER BY created_at DESC",
        &[],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    let mut orders = Vec::new();
    
    for row in rows {
        let status_str: String = row.get("status");
        let status = OrderStatus::from_str(&status_str).unwrap_or(OrderStatus::Received);
        
        orders.push(Order {
            id: row.get("id"),
            order_number: row.get("order_number"),
            customer_name: row.get("customer_name"),
            customer_phone: row.get("customer_phone"),
            pickup_time: row.get("pickup_time"),
            notes: row.get("notes"),
            status,
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        });
    }
    
    Ok(orders)
}

fn get_order_by_id(pool: &DbPool, id: i64) -> Result<Option<(Order, Vec<OrderItem>)>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let order_row = conn.query_opt(
        "SELECT id, order_number, customer_name, customer_phone, pickup_time, 
                notes, status, created_at, updated_at
         FROM orders WHERE id = $1",
        &[&id],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    let (order, items) = if let Some(row) = order_row {
        let status_str: String = row.get("status");
        let status = OrderStatus::from_str(&status_str).unwrap_or(OrderStatus::Received);
        
        let order = Order {
            id: row.get("id"),
            order_number: row.get("order_number"),
            customer_name: row.get("customer_name"),
            customer_phone: row.get("customer_phone"),
            pickup_time: row.get("pickup_time"),
            notes: row.get("notes"),
            status,
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        };
        
        let item_rows = conn.query(
            "SELECT id, order_id, product_id, product_name, quantity, 
                    unit_price::text, cost_at_order::text
             FROM order_items WHERE order_id = $1",
            &[&order.id],
        ).map_err(|e| format!("Query error: {}", e))?;
        
        let mut items = Vec::new();
        for item_row in item_rows {
            let unit_price_str: String = item_row.get("unit_price");
            let cost_at_order_str: String = item_row.get("cost_at_order");
            
            let unit_price = rust_decimal::Decimal::from_str(&unit_price_str)
                .unwrap_or(rust_decimal::Decimal::ZERO);
            let cost_at_order = rust_decimal::Decimal::from_str(&cost_at_order_str)
                .unwrap_or(rust_decimal::Decimal::ZERO);
            
            items.push(OrderItem {
                id: item_row.get("id"),
                order_id: item_row.get("order_id"),
                product_id: item_row.get("product_id"),
                product_name: item_row.get("product_name"),
                quantity: item_row.get("quantity"),
                unit_price,
                cost_at_order,
            });
        }
        
        (order, items)
    } else {
        return Ok(None);
    };
    
    Ok(Some((order, items)))
}

fn get_recent_orders_count(pool: &DbPool) -> Result<i64, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let result = conn.query_one(
        "SELECT COUNT(*) FROM orders 
         WHERE created_at >= NOW() - INTERVAL '7 days'",
        &[],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    Ok(result.get("count"))
}

fn update_status_in_db(pool: &DbPool, id: i64, status: &OrderStatus) -> Result<(), String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    conn.execute(
        "UPDATE orders SET status = $1, updated_at = NOW() WHERE id = $2",
        &[&status.as_str(), &id],
    ).map_err(|e| format!("Update error: {}", e))?;
    
    Ok(())
}

fn generate_report(
    pool: &DbPool,
    start_date: &chrono::NaiveDate,
    end_date: &chrono::NaiveDate,
    report_type: &str,
) -> Result<Vec<HashMap<String, String>>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let start_ts = start_date.and_hms_opt(0, 0, 0).unwrap();
    let end_ts = end_date.and_hms_opt(23, 59, 59).unwrap();
    
    let rows: Vec<postgres::Row> = match report_type {
        "by_day" => {
            conn.query(
                r#"SELECT 
                    DATE(o.created_at) as date,
                    COALESCE(SUM(oi.cost_at_order * oi.quantity), 0)::text as total_cost,
                    COALESCE(SUM(oi.unit_price * oi.quantity), 0)::text as total_revenue,
                    COALESCE(SUM((oi.unit_price - oi.cost_at_order) * oi.quantity), 0)::text as total_margin,
                    COUNT(DISTINCT o.id)::text as order_count,
                    SUM(oi.quantity)::text as total_items
                 FROM orders o
                 JOIN order_items oi ON o.id = oi.order_id
                 WHERE o.created_at >= $1 AND o.created_at <= $2
                   AND o.status != 'cancelled'
                 GROUP BY DATE(o.created_at)
                 ORDER BY DATE(o.created_at)"#,
                &[&start_ts, &end_ts],
            ).map_err(|e| format!("Query error: {}", e))?
        }
        "by_product" => {
            conn.query(
                r#"SELECT 
                    p.id as product_id,
                    p.name as product_name,
                    c.name as category_name,
                    SUM(oi.quantity)::text as units_sold,
                    COALESCE(SUM(oi.cost_at_order * oi.quantity), 0)::text as total_cost,
                    COALESCE(SUM(oi.unit_price * oi.quantity), 0)::text as total_revenue,
                    COALESCE(SUM((oi.unit_price - oi.cost_at_order) * oi.quantity), 0)::text as total_margin,
                    (SUM(oi.unit_price * oi.quantity) / NULLIF(SUM(oi.quantity), 0))::text as avg_unit_price,
                    (SUM(oi.cost_at_order * oi.quantity) / NULLIF(SUM(oi.quantity), 0))::text as avg_unit_cost
                 FROM products p
                 JOIN categories c ON p.category_id = c.id
                 JOIN order_items oi ON p.id = oi.product_id
                 JOIN orders o ON oi.order_id = o.id
                 WHERE o.created_at >= $1 AND o.created_at <= $2
                   AND o.status != 'cancelled'
                 GROUP BY p.id, c.id
                 ORDER BY total_margin DESC"#,
                &[&start_ts, &end_ts],
            ).map_err(|e| format!("Query error: {}", e))?
        }
        "by_category" => {
            conn.query(
                r#"SELECT 
                    c.id as category_id,
                    c.name as category_name,
                    COUNT(DISTINCT p.id)::text as products_count,
                    SUM(oi.quantity)::text as units_sold,
                    COALESCE(SUM(oi.cost_at_order * oi.quantity), 0)::text as total_cost,
                    COALESCE(SUM(oi.unit_price * oi.quantity), 0)::text as total_revenue,
                    COALESCE(SUM((oi.unit_price - oi.cost_at_order) * oi.quantity), 0)::text as total_margin
                 FROM categories c
                 LEFT JOIN products p ON c.id = p.category_id
                 LEFT JOIN order_items oi ON p.id = oi.product_id
                 LEFT JOIN orders o ON oi.order_id = o.id
                 WHERE (o.created_at >= $1 OR o.created_at IS NULL) 
                   AND (o.created_at <= $2 OR o.created_at IS NULL)
                   AND (o.status != 'cancelled' OR o.status IS NULL)
                 GROUP BY c.id
                 ORDER BY total_margin DESC"#,
                &[&start_ts, &end_ts],
            ).map_err(|e| format!("Query error: {}", e))?
        }
        _ => Vec::new(),
    };
    
    // Now convert rows to HashMaps - handle per-type conversion after
    let mut results = Vec::new();
    
    if report_type == "by_day" {
        for row in rows {
            let mut map = HashMap::new();
            map.insert("date".to_string(), row.get::<_, chrono::NaiveDate>("date").to_string());
            map.insert("total_cost".to_string(), row.get::<_, String>("total_cost"));
            map.insert("total_revenue".to_string(), row.get::<_, String>("total_revenue"));
            map.insert("total_margin".to_string(), row.get::<_, String>("total_margin"));
            map.insert("order_count".to_string(), row.get::<_, i64>("order_count").to_string());
            map.insert("total_items".to_string(), row.get::<_, i64>("total_items").to_string());
            results.push(map);
        }
    } else if report_type == "by_product" {
        for row in rows {
            let mut map = HashMap::new();
            map.insert("product_id".to_string(), row.get::<_, i32>("product_id").to_string());
            map.insert("product_name".to_string(), row.get::<_, String>("product_name"));
            map.insert("category_name".to_string(), row.get::<_, String>("category_name"));
            map.insert("units_sold".to_string(), row.get::<_, i64>("units_sold").to_string());
            map.insert("total_cost".to_string(), row.get::<_, String>("total_cost"));
            map.insert("total_revenue".to_string(), row.get::<_, String>("total_revenue"));
            map.insert("total_margin".to_string(), row.get::<_, String>("total_margin"));
            map.insert("avg_unit_price".to_string(), row.get::<_, String>("avg_unit_price"));
            map.insert("avg_unit_cost".to_string(), row.get::<_, String>("avg_unit_cost"));
            results.push(map);
        }
    } else if report_type == "by_category" {
        for row in rows {
            let mut map = HashMap::new();
            map.insert("category_id".to_string(), row.get::<_, i32>("category_id").to_string());
            map.insert("category_name".to_string(), row.get::<_, String>("category_name"));
            map.insert("products_count".to_string(), row.get::<_, i64>("products_count").to_string());
            map.insert("units_sold".to_string(), row.get::<_, i64>("units_sold").to_string());
            map.insert("total_cost".to_string(), row.get::<_, String>("total_cost"));
            map.insert("total_revenue".to_string(), row.get::<_, String>("total_revenue"));
            map.insert("total_margin".to_string(), row.get::<_, String>("total_margin"));
            results.push(map);
        }
    }
    
    Ok(results)
}

fn report_rows_to_csv(rows: &[HashMap<String, String>]) -> String {
    if rows.is_empty() {
        return String::from("No data\n");
    }
    
    let mut csv = String::new();
    
    // Get headers from first row
    let headers: Vec<&String> = rows[0].keys().collect();
    csv.push_str(&headers.iter().map(|h| format!("\"{}\"", h)).collect::<Vec<_>>().join(","));
    csv.push('\n');
    
    // Add data rows
    for row in rows {
        let values: Vec<String> = headers.iter()
            .map(|h| row.get(*h).map(|v| v.clone()).unwrap_or_default())
            .map(|v| format!("\"{}\"", v.replace('"', "\"\"")))
            .collect();
        csv.push_str(&values.join(","));
        csv.push('\n');
    }
    
    csv
}

// -----------------------------------------------------------------------------
// HTML rendering
// -----------------------------------------------------------------------------

fn render_orders_list(orders: Vec<Order>) -> String {
    let mut html = String::new();
    
    html.push_str(r#"<h2>Orders</h2>
<div class="orders-actions">
    <a href="/admin/reports" class="btn">View Reports</a>
</div>

<section class="orders-list">
    <table class="orders-table">
        <thead>
            <tr>
                <th>Order #</th>
                <th>Customer</th>
                <th>Pickup Time</th>
                <th>Status</th>
                <th>Created</th>
                <th>Actions</th>
            </tr>
        </thead>
        <tbody>"#);
    
    if orders.is_empty() {
        html.push_str("<tr><td colspan=\"6\">No orders found.</td></tr>");
    } else {
        for order in &orders {
            html.push_str(&format!(
                r#"<tr>
    <td><a href="/admin/orders/{}">{}</a></td>
    <td>{}</td>
    <td>{}</td>
    <td><span class="status status-{}">{}</span></td>
    <td>{}</td>
    <td>
        <a href="/admin/orders/{}">View</a>
    </td>
</tr>"#,
                order.id,
                html_escape(&order.order_number),
                html_escape(&order.customer_name),
                order.pickup_time.format("%b %d, %H:%M"),
                order.status.as_str(),
                order.status.as_str(),
                order.created_at.format("%b %d, %H:%M"),
                order.id
            ));
        }
    }
    
    html.push_str("</tbody></table></section>");
    
    html
}

fn render_order_detail(
    order: &Order,
    items: &[OrderItem],
    csrf_token: &str,
) -> String {
    let mut html = format!(
        r#"<h2>Order: {}</h2>
<article class="order-detail">
    <div class="order-info">
        <p><strong>Customer:</strong> {}</p>
        <p><strong>Phone:</strong> {}</p>
        <p><strong>Pickup Time:</strong> {}</p>
        <p><strong>Status:</strong> <span class="status status-{}">{}</span></p>
        <p><strong>Order Placed:</strong> {}</p>
        {}
    </div>
    
    <section class="order-items">
        <h3>Items</h3>
        <table>
            <thead>
                <tr>
                    <th>Product</th>
                    <th>Qty</th>
                    <th>Unit Price</th>
                    <th>Cost</th>
                    <th>Revenue</th>
                    <th>Margin</th>
                </tr>
            </thead>
            <tbody>"#,
        html_escape(&order.order_number),
        html_escape(&order.customer_name),
        html_escape(&order.customer_phone),
        order.pickup_time.format("%A, %B %d, %Y at %I:%M %p"),
        order.status.as_str(),
        order.status.as_str(),
        order.created_at.format("%b %d, %Y at %H:%M"),
        order.notes.as_ref()
            .map(|n| format!("<p><strong>Notes:</strong> {}</p>", html_escape(n)))
            .unwrap_or_default()
    );
    
    let mut total_revenue = rust_decimal::Decimal::ZERO;
    let mut total_cost = rust_decimal::Decimal::ZERO;
    
    for item in items {
        let revenue = item.unit_price * rust_decimal::Decimal::from(item.quantity);
        let cost = item.cost_at_order * rust_decimal::Decimal::from(item.quantity);
        let margin = revenue - cost;
        
        total_revenue += revenue;
        total_cost += cost;
        
        html.push_str(&format!(
            r#"<tr>
    <td>{}</td>
    <td>{}</td>
    <td>${}</td>
    <td>${}</td>
    <td>${}</td>
    <td>${}</td>
</tr>"#,
            html_escape(&item.product_name),
            item.quantity,
            item.unit_price,
            item.cost_at_order,
            revenue,
            margin
        ));
    }
    
    let allowed_statuses = order.status.allowed_transitions();
    let status_options: String = allowed_statuses
        .iter()
        .map(|s| {
            let selected = if s == &order.status.as_str() { "selected" } else { "" };
            format!(r#"<option value="{}" {}>{}</option>"#, s, selected, s)
        })
        .collect::<Vec<_>>()
        .join("\n                    ");
    
    html.push_str(&format!(
        r#"</tbody>
        </table>
        
        <div class="order-totals">
            <p><strong>Total Cost:</strong> ${}</p>
            <p><strong>Total Revenue:</strong> ${}</p>
            <p><strong>Margin:</strong> ${}</p>
        </div>
    </section>
    
    <section class="order-actions">
        <h3>Update Status</h3>
        <form action="/admin/orders/{}/status" method="post" class="status-form">
            <input type="hidden" name="_csrf_token" value="{}">
            <select name="status" required>
                {}
            </select>
            <button type="submit" class="btn">Update</button>
        </form>
    </section>
    
    <p><a href="/admin/orders" class="btn btn-secondary">Back to Orders</a></p>
</article>"#,
        total_cost,
        total_revenue,
        total_revenue - total_cost,
        order.id,
        html_escape(csrf_token),
        status_options
    ));
    
    html
}

fn render_reports_form(csrf_token: &str) -> String {
    let today = Utc::now().date_naive();
    let week_ago = today - chrono::Duration::days(7);
    
    format!(
        r#"<h2>Cost Reports</h2>
<form action="/admin/reports" method="post" class="report-form">
    <input type="hidden" name="_csrf_token" value="{}">
    
    <div class="form-group">
        <label for="start_date">Start Date *</label>
        <input type="date" id="start_date" name="start_date" value="{}" required>
    </div>
    
    <div class="form-group">
        <label for="end_date">End Date *</label>
        <input type="date" id="end_date" name="end_date" value="{}" required>
    </div>
    
    <fieldset>
        <legend>Report Type</legend>
        <div class="radio-group">
            <label>
                <input type="radio" name="report_type" value="by_day" checked>
                By Day
            </label>
            <label>
                <input type="radio" name="report_type" value="by_product">
                By Product
            </label>
            <label>
                <input type="radio" name="report_type" value="by_category">
                By Category
            </label>
        </div>
    </fieldset>
    
    <button type="submit" class="btn">Generate Report</button>
</form>

<div class="report-examples">
    <h3>Report Types</h3>
    <ul>
        <li><strong>By Day:</strong> Daily totals of cost, revenue, and margin</li>
        <li><strong>By Product:</strong> Breakdown of sales and margins per product</li>
        <li><strong>By Category:</strong> Aggregated performance by menu categories</li>
    </ul>
</div>"#,
        html_escape(csrf_token),
        week_ago.format("%Y-%m-%d"),
        today.format("%Y-%m-%d")
    )
}

fn render_report_result(
    rows: Vec<HashMap<String, String>>,
    start_date: chrono::NaiveDate,
    end_date: chrono::NaiveDate,
    report_type: &str,
) -> String {
    let mut html = String::new();
    
    html.push_str(&format!(
        r#"<h2>Report: {}</h2>
<p class="date-range">Period: {} to {}</p>
<p><a href="/admin/reports/{}/csv" class="btn">Download CSV</a> <a href="/admin/reports" class="btn btn-secondary">Generate New Report</a></p>"#,
        match report_type {
            "by_day" => "By Day",
            "by_product" => "By Product",
            "by_category" => "By Category",
            _ => "Report",
        },
        start_date.format("%Y-%m-%d"),
        end_date.format("%Y-%m-%d"),
        report_type
    ));
    
    if rows.is_empty() {
        html.push_str("<p>No data for the selected period.</p>");
        return html;
    }
    
    // Get headers
    let headers: Vec<&String> = rows[0].keys().collect();
    
    html.push_str("<table class=\"report-table\"><thead><tr>");
    for header in &headers {
        html.push_str(&format!("<th>{}</th>", html_escape(header)));
    }
    html.push_str("</tr></thead><tbody>");
    
    for row in &rows {
        html.push_str("<tr>");
        for header in &headers {
            let value = row.get(*header).map(|v| v.as_str()).unwrap_or("");
            html.push_str(&format!("<td>{}</td>", html_escape(value)));
        }
        html.push_str("</tr>");
    }
    
    html.push_str("</tbody></table>");
    
    html
}
