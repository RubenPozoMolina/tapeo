//! HTTP request handlers

use std::collections::HashMap;
use std::io::Cursor;
use std::str::FromStr;
use tokio_postgres::Client;
use tiny_http::{Request, Response, StatusCode, Header};

use crate::auth;
use crate::models::{Order, OrderStatus, Product};
use crate::http::handlers::templates::OrderInfo;
use crate::db::queries;
use crate::error::{AppError, log_error};
use crate::http::responses::ResponseBuilder;
use crate::session;
use crate::session::SessionManager;
use crate::validation;

pub mod templates;

#[derive(Clone)]
pub struct HandlerState {
    pub db_pool: deadpool_postgres::Pool,
    pub session_manager: SessionManager,
    pub config: crate::config::Config,
}

impl HandlerState {
    pub fn new(
        db_pool: deadpool_postgres::Pool,
        session_manager: SessionManager,
        config: crate::config::Config,
    ) -> Self {
        Self {
            db_pool,
            session_manager,
            config,
        }
    }
}

// ============================================================================
// Public Area Handlers
// ============================================================================

pub async fn handle_menu(state: &HandlerState, _req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(e) => {
            log_error(&AppError::DatabaseError(e.to_string()));
            return ResponseBuilder::error(&AppError::InternalError);
        }
    };

    let categories = match queries::get_categories(&client) {
        Ok(c) => c,
        Err(e) => {
            log_error(&AppError::DatabaseError(e.to_string()));
            return ResponseBuilder::error(&AppError::InternalError);
        }
    };

    let products = match queries::get_available_products(&client) {
        Ok(p) => p,
        Err(e) => {
            log_error(&AppError::DatabaseError(e.to_string()));
            return ResponseBuilder::error(&AppError::InternalError);
        }
    };

    let mut products_by_category: HashMap<i32, Vec<&Product>> = HashMap::new();
    for product in &products {
        products_by_category
            .entry(product.category_id)
            .or_insert_with(Vec::new)
            .push(product);
    }

    let html = templates::render_menu(&categories, &products_by_category);
    ResponseBuilder::new().body(html).build()
}

pub async fn handle_cart(_state: &HandlerState, _req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let html = templates::render_cart();
    ResponseBuilder::new().body(html).build()
}

pub async fn handle_submit_order(state: &HandlerState, body: &[u8]) -> Response<Cursor<Vec<u8>>> {
    use serde_json::from_str;

    let form_data = validation::parse_form_data(body);

    let customer_name = form_data.get("customer_name").map(|s| s.as_str()).unwrap_or("");
    let phone = form_data.get("phone").map(|s| s.as_str()).unwrap_or("");
    let pickup_time_str = form_data.get("pickup_time").map(|s| s.as_str()).unwrap_or("");
    let notes = form_data.get("notes").map(|s| s.as_str());

    let validation = validation::validate_order_input(customer_name, phone, pickup_time_str, notes);
    if !validation.valid {
        return return_order_form_with_errors(customer_name, phone, pickup_time_str, notes, &validation.errors);
    }

    let items_binding = form_data.get("items").map(|s| s.as_str()).unwrap_or("");
    let items_json = items_binding.trim_matches('\'');
    let cart_items: HashMap<i32, i32> = match from_str::<HashMap<i32, i32>>(items_json) {
        Ok(items) if !items.is_empty() => items,
        _ => {
            return return_order_form_with_errors(customer_name, phone, pickup_time_str, notes,
                &vec!["Please add items to your cart".to_string()]);
        }
    };

    if cart_items.is_empty() {
        return return_order_form_with_errors(customer_name, phone, pickup_time_str, notes,
            &vec!["Cart is empty".to_string()]);
    }

    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(e) => {
            log_error(&AppError::DatabaseError(e.to_string()));
            return ResponseBuilder::error(&AppError::InternalError);
        }
    };

    let products = match queries::get_available_products(&client) {
        Ok(p) => p,
        Err(e) => {
            log_error(&AppError::DatabaseError(e.to_string()));
            return ResponseBuilder::error(&AppError::InternalError);
        }
    };

    let products_map: HashMap<i32, (String, rust_decimal::Decimal, rust_decimal::Decimal, bool)> = products
        .iter()
        .map(|p| (p.id, (p.name.clone(), p.price, p.cost, p.available)))
        .collect();

    let validation = validation::validate_cart_items(&cart_items, &products_map);
    if !validation.valid {
        return return_order_form_with_errors(customer_name, phone, pickup_time_str, notes, &validation.errors);
    }

    // Create order
    let order_result = create_order_with_items(&client, customer_name, phone, pickup_time_str, notes, &cart_items);

    match order_result {
        Ok(order_number) => {
            let html = templates::render_confirmation(&order_number);
            ResponseBuilder::new().body(html).build()
        }
        Err(e) => {
            log_error(&e);
            return return_order_form_with_errors(customer_name, phone, pickup_time_str, notes,
                &vec![format!("Failed to create order: {}", e)]);
        }
    }
}

fn return_order_form_with_errors(name: &str, phone: &str, pickup_time: &str, notes: Option<&str>, errors: &[String]) -> Response<Cursor<Vec<u8>>> {
    let escaped_errors: Vec<String> = errors.iter().map(|e| validation::escape_html(e)).collect();
    let escaped_name = validation::escape_html(name);
    let escaped_phone = validation::escape_html(phone);
    let escaped_pickup = validation::escape_html(pickup_time);
    let escaped_notes = notes.map(|n| validation::escape_html(n)).unwrap_or_default();

    let html = templates::render_order_form(&escaped_name, &escaped_phone, &escaped_pickup, &escaped_notes, &escaped_errors);
    ResponseBuilder::new().body(html).build()
}

fn create_order_with_items(
    client: &Client,
    customer_name: &str,
    phone: &str,
    pickup_time_str: &str,
    notes: Option<&str>,
    cart_items: &HashMap<i32, i32>,
) -> Result<String, AppError> {
    let picktime = chrono::DateTime::parse_from_rfc3339(pickup_time_str)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .map_err(|_| AppError::BadRequest("Invalid pickup time".to_string()))?;

    let order_number = format!("ORD-{}", uuid::Uuid::new_v4());

    let mut total_cost = rust_decimal::Decimal::ZERO;
    let mut total_revenue = rust_decimal::Decimal::ZERO;
    let mut total_margin = rust_decimal::Decimal::ZERO;

    let transaction = client.transaction()
        .map_err(|e| AppError::DatabaseError(e.to_string()))?;

    for (product_id, quantity) in cart_items {
        let product = queries::get_product(&transaction, *product_id)
            .map_err(|e| AppError::DatabaseError(e.to_string()))?
            .ok_or_else(|| AppError::BadRequest(format!("Product {} not found", product_id)))?;

        let cost = product.cost * rust_decimal::Decimal::from(*quantity);
        let revenue = product.price * rust_decimal::Decimal::from(*quantity);
        let margin = revenue - cost;

        total_cost += cost;
        total_revenue += revenue;
        total_margin += margin;

        queries::add_order_item(
            &transaction,
            0, // Will be set by order creation
            product.id,
            &product.name,
            *quantity,
            &product.cost,
            &product.price,
        )
        .map_err(|e| AppError::DatabaseError(e.to_string()))?;
    }

    let order_id = queries::create_order(
        &transaction,
        &order_number,
        customer_name,
        phone,
        &picktime,
        notes,
        &total_cost,
        &total_revenue,
        &total_margin,
    )
    .map_err(|e| AppError::DatabaseError(e.to_string()))?;

    // Update order status to get the ID
    drop(transaction);
    
    let transaction = client.transaction()
        .map_err(|e| AppError::DatabaseError(e.to_string()))?;

    // Re-fetch the order to get items with correct order_id
    if let Some(mut order) = queries::get_order(&transaction, order_id)
        .map_err(|e| AppError::DatabaseError(e.to_string()))?
    {
        order.id = order_id;
        let _ = order;
    }

    transaction.commit()
        .map_err(|e| AppError::DatabaseError(e.to_string()))?;

    Ok(order_number)
}

// ============================================================================
// Admin Authentication Handlers
// ============================================================================

pub async fn handle_login(state: &HandlerState, _req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    // Check if already logged in
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::redirect("/admin/login"),
    };

    if let Some(session_id) = get_session_id(_req) {
        if let Ok(Some(session)) = queries::get_session(&client, &session_id) {
            if !session.is_expired() {
                return ResponseBuilder::redirect("/admin/dashboard");
            }
        }
    }

    let html = templates::render_login(None);
    ResponseBuilder::new().body(html).build()
}

pub async fn handle_login_submit(state: &HandlerState, body: &[u8]) -> Response<Cursor<Vec<u8>>> {
    let form_data = validation::parse_form_data(body);
    let username = form_data.get("username").map(|s| s.as_str()).unwrap_or("");
    let password = form_data.get("password").map(|s| s.as_str()).unwrap_or("");

    let validation = validation::validate_login(username, password);
    if !validation.valid {
        return ResponseBuilder::redirect("/admin/login");
    }

    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::redirect("/admin/login"),
    };

    let user = match queries::get_user_by_username(&client, username) {
        Ok(Some(u)) => u,
        Ok(None) | Err(_) => return ResponseBuilder::redirect("/admin/login"),
    };

    let valid = match auth::verify_password(password, &user.password_hash) {
        Ok(v) => v,
        Err(_) => return ResponseBuilder::redirect("/admin/login"),
    };

    if !valid {
        return ResponseBuilder::redirect("/admin/login");
    }

    let session_result = state.session_manager.create(&client, user.id);
    match session_result {
        Ok(session) => {
            let cookie = session::create_session_cookie(&session, &state.session_manager.cookie_settings());

            let body = vec![0];
            let mut headers = vec![
                Header::from_bytes(b"Set-Cookie", cookie.as_bytes()).unwrap(),
                Header::from_bytes(b"Location", b"/admin/dashboard").unwrap(),
            ];

            Response::new(
                StatusCode(303),
                headers,
                Cursor::new(body),
                Some(0),
                None,
            )
        }
        Err(_) => ResponseBuilder::redirect("/admin/login"),
    }
}

pub async fn handle_logout(state: &HandlerState, req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::redirect("/admin/login"),
    };

    if let Some(session_id) = get_session_id(req) {
        let _ = queries::delete_session(&client, &session_id);
    }

    Response::new(
        StatusCode(303),
        vec![
            Header::from_bytes(b"Location", b"/admin/login").unwrap(),
            Header::from_bytes(b"Set-Cookie", b"tapeo_session=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0").unwrap(),
        ],
        Cursor::new(vec![]),
        Some(0),
        None,
    )
}

// ============================================================================
// Admin Dashboard Handlers
// ============================================================================

pub async fn handle_dashboard(state: &HandlerState, req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let session_id = match get_session_id(req) {
        Some(id) => id,
        None => return ResponseBuilder::redirect("/admin/login"),
    };

    let session = match queries::get_session(&client, &session_id) {
        Ok(Some(s)) if !s.is_expired() => s,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    let user = match queries::get_user_by_id(&client, session.user_id) {
        Ok(Some(u)) => u,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    let html = templates::render_dashboard(&user.username, None);
    ResponseBuilder::new().body(html).build()
}

// ============================================================================
// Report Handlers
// ============================================================================

pub async fn handle_reports(state: &HandlerState, req: Option<&Request>, url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let session_id = match get_session_id(req) {
        Some(id) => id,
        None => return ResponseBuilder::redirect("/admin/login"),
    };

    let session = match queries::get_session(&client, &session_id) {
        Ok(Some(s)) if !s.is_expired() => s,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    let user = match queries::get_user_by_id(&client, session.user_id) {
        Ok(Some(u)) => u,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    let query = url.split('?').skip(1).next().unwrap_or("");
    let params = super::router::parse_query_string(query);

    let start = params.get("start").map(|s| s.as_str());
    let end = params.get("end").map(|s| s.as_str());

    let (start_date, end_date) = if let Some((s, e)) = validation::validate_date_range(start, end) {
        (s, e)
    } else {
        let now = chrono::Utc::now();
        (now - chrono::Duration::days(30), now)
    };

    let daily_report = match queries::get_daily_report(&client, &start_date, &end_date) {
        Ok(r) => r,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let product_report = match queries::get_product_report(&client, &start_date, &end_date) {
        Ok(r) => r,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let category_report = match queries::get_category_report(&client, &start_date, &end_date) {
        Ok(r) => r,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let html = templates::render_reports(
        &user.username,
        &daily_report,
        &product_report,
        &category_report,
        start_date.format("%Y-%m-%d").to_string(),
        end_date.format("%Y-%m-%d").to_string(),
    );

    ResponseBuilder::new().body(html).build()
}

// ============================================================================
// Order Management Handlers
// ============================================================================

pub async fn handle_orders(state: &HandlerState, req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let session_id = match get_session_id(req) {
        Some(id) => id,
        None => return ResponseBuilder::redirect("/admin/login"),
    };

    let session = match queries::get_session(&client, &session_id) {
        Ok(Some(s)) if !s.is_expired() => s,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    let user = match queries::get_user_by_id(&client, session.user_id) {
        Ok(Some(u)) => u,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    let orders = match queries::get_all_orders(&client) {
        Ok(orders) => orders,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let orders_with_items: Vec<OrderInfo> = orders
        .into_iter()
        .filter_map(|o| {
            queries::get_order_items(&client, o.id)
                .ok()
                .map(|items| OrderInfo { order: o, items })
        })
        .collect();

    let html = templates::render_orders(&user.username, orders_with_items);
    ResponseBuilder::new().body(html).build()
}

pub async fn handle_update_status(state: &HandlerState, body: &[u8], _req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let form_data = validation::parse_form_data(body);

    let order_id: i32 = match form_data.get("order_id").and_then(|s| s.parse().ok()) {
        Some(id) => id,
        None => return ResponseBuilder::redirect("/admin/orders"),
    };

    let new_status: OrderStatus = match form_data.get("status").and_then(|s| OrderStatus::from_str(s).ok()) {
        Some(status) => status,
        None => return ResponseBuilder::redirect("/admin/orders"),
    };

    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::redirect("/admin/orders"),
    };

    let session_id = match get_session_id(_req) {
        Some(id) => id,
        None => return ResponseBuilder::redirect("/admin/login"),
    };

    let _session = match queries::get_session(&client, &session_id) {
        Ok(Some(s)) if !s.is_expired() => s,
        _ => return ResponseBuilder::redirect("/admin/login"),
    };

    if let Err(e) = queries::update_order_status(&client, order_id, new_status) {
        log_error(&AppError::DatabaseError(e.to_string()));
        return ResponseBuilder::redirect("/admin/orders");
    }

    ResponseBuilder::redirect("/admin/orders")
}

// ============================================================================
// CSV Export Handler
// ============================================================================

pub async fn handle_csv_export(state: &HandlerState, req: Option<&Request>, url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let session_id = match get_session_id(req) {
        Some(id) => id,
        None => {
            return Response::new(
                StatusCode(303),
                vec![Header::from_bytes(b"Location", b"/admin/login").unwrap()],
                Cursor::new(vec![]),
                Some(0),
                None,
            );
        }
    };

    let session = match queries::get_session(&client, &session_id) {
        Ok(Some(s)) if !s.is_expired() => s,
        _ => {
            return Response::new(
                StatusCode(303),
                vec![Header::from_bytes(b"Location", b"/admin/login").unwrap()],
                Cursor::new(vec![]),
                Some(0),
                None,
            );
        }
    };

    let _user = match queries::get_user_by_id(&client, session.user_id) {
        Ok(Some(u)) => u,
        _ => {
            return Response::new(
                StatusCode(303),
                vec![Header::from_bytes(b"Location", b"/admin/login").unwrap()],
                Cursor::new(vec![]),
                Some(0),
                None,
            );
        }
    };

    let query = url.split('?').skip(1).next().unwrap_or("");
    let params = super::router::parse_query_string(query);

    let start = params.get("start").map(|s| s.as_str());
    let end = params.get("end").map(|s| s.as_str());

    let (start_date, end_date) = if let Some((s, e)) = validation::validate_date_range(start, end) {
        (s, e)
    } else {
        let now = chrono::Utc::now();
        (now - chrono::Duration::days(30), now)
    };

    let orders = match queries::get_orders_in_range(&client, &start_date, &end_date) {
        Ok(o) => o,
        Err(_) => return ResponseBuilder::error(&AppError::InternalError),
    };

    let mut csv = String::new();
    csv.push_str("Order Number,Customer Name,Phone,Order Date,Product,Quantity,Unit Price,Cost,Margin\n");

    for order in &orders {
        let items = match queries::get_order_items(&client, order.id) {
            Ok(items) => items,
            Err(_) => continue,
        };

        for item in &items {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}\n",
                validation::escape_csv(&order.order_number),
                validation::escape_csv(&order.customer_name),
                order.phone,
                order.created_at,
                validation::escape_csv(&item.product_name),
                item.quantity,
                item.unit_price,
                item.cost,
                item.margin,
            ));
        }
    }

    let body = csv.into_bytes();

    Response::new(
        StatusCode(200),
        vec![
            Header::from_bytes(b"Content-Type", b"text/csv; charset=utf-8").unwrap(),
            Header::from_bytes(b"Content-Disposition", b"attachment; filename=\"report.csv\"").unwrap(),
            Header::from_bytes(b"Content-Length", body.len().to_string().as_bytes()).unwrap(),
        ],
        Cursor::new(body.clone()),
        Some(body.len()),
        None,
    )
}

// ============================================================================
// API Handlers
// ============================================================================

pub fn handle_health() -> Response<Cursor<Vec<u8>>> {
    let body = br#"{"status":"ok"}"#.to_vec();
    let body_len = body.len();

    Response::new(
        StatusCode(200),
        vec![
            Header::from_bytes(b"Content-Type", b"application/json").unwrap(),
            Header::from_bytes(b"Content-Length", body_len.to_string().as_bytes()).unwrap(),
        ],
        Cursor::new(body),
        Some(body_len),
        None,
    )
}

pub async fn handle_api_products(state: &HandlerState, _req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let client = match state.db_pool.get().await {
        Ok(c) => c,
        Err(_) => return crate::http::responses::JsonBuilder::error(&AppError::InternalError),
    };

    let products = match queries::get_available_products(&client) {
        Ok(p) => p,
        Err(_) => return crate::http::responses::JsonBuilder::error(&AppError::InternalError),
    };

    crate::http::responses::JsonBuilder::new(&products).build()
}

pub async fn handle_api_cart(_state: &HandlerState, _req: Option<&Request>, _url: &str) -> Response<Cursor<Vec<u8>>> {
    let body = br#"{"items":[],"total":0}"#.to_vec();
    let body_len = body.len();

    Response::new(
        StatusCode(200),
        vec![
            Header::from_bytes(b"Content-Type", b"application/json").unwrap(),
            Header::from_bytes(b"Content-Length", body_len.to_string().as_bytes()).unwrap(),
        ],
        Cursor::new(body),
        Some(body_len),
        None,
    )
}

// ============================================================================
// Static Files Handler
// ============================================================================

pub async fn handle_static(state: &HandlerState, path: &str) -> Response<Cursor<Vec<u8>>> {
    use std::fs;
    use std::path::Path;

    let full_path = Path::new(&state.config.static_path).join(path);

    if !full_path.exists() || !full_path.is_file() {
        return ResponseBuilder::error(&AppError::NotFound);
    }

    let mime_type = mime_guess::from_path(&full_path)
        .first_or_octet_stream()
        .to_string();

    match fs::read(&full_path) {
        Ok(contents) => {
            let mut headers = vec![
                Header::from_bytes(b"Content-Type", mime_type.as_bytes()).unwrap(),
                Header::from_bytes(b"Cache-Control", b"public, max-age=3600").unwrap(),
            ];
            headers.push(Header::from_bytes(b"Content-Length", contents.len().to_string().as_bytes()).unwrap());

            Response::new(
                StatusCode(200),
                headers,
                Cursor::new(contents.clone()),
                Some(contents.len()),
                None,
            )
        }
        Err(e) => {
            log_error(&AppError::InternalError);
            ResponseBuilder::error(&AppError::InternalError)
        }
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

use super::responses::JsonBuilder;

fn get_session_id(req: Option<&Request>) -> Option<String> {
    for header in req?.headers() {
        if header.field.as_str() == "Cookie" {
            let cookie_header = header.value.as_str();
            for pair in cookie_header.split(';') {
                let pair = pair.trim();
                if let Some((name, value)) = pair.split_once('=') {
                    if name.trim() == "tapeo_session" {
                        let id = value.trim().to_string();
                        // Basic validation - should be URL-safe base64
                        if !id.is_empty() && id.len() < 100 && id.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
                            return Some(id);
                        }
                    }
                }
            }
        }
    }
    None
}


