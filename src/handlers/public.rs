//! Public area handlers.
//!
//! These handlers serve the public-facing parts of the application:
//! menu browsing, cart management, and order placement.

use std::collections::HashMap;
use std::io::Cursor;
use std::str::FromStr;
use std::sync::Arc;

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use tiny_http::{Header, Request, Response};
use tracing;

use crate::context::AppState;
use crate::models::{CartItem, Order, OrderItem, OrderStatus, Product};
use crate::utils::html_escape;

/// Database connection pool type alias
type DbPool = r2d2::Pool<r2d2_postgres::PostgresConnectionManager<tokio_postgres::NoTls>>;

/// Home page - redirect to menu.
pub fn index(_app_state: &Arc<AppState>) -> Response<Cursor<Vec<u8>>> {
    html_response_redirect(302, "/menu", "Redirecting...", "Redirecting to menu...")
}

/// Menu page - display all categories and products.
pub fn menu(app_state: &Arc<AppState>) -> Response<Cursor<Vec<u8>>> {
    match get_all_categories_with_products(&app_state.db_pool) {
        Ok(categories) => {
            let html = render_menu(categories);
            html_response(200, "Menu - Tapeo", &html)
        }
        Err(e) => {
            tracing::error!("Failed to load menu: {}", e);
            html_response(500, "Error", "Failed to load menu")
        }
    }
}

/// Cart page - show current cart contents.
pub fn cart(app_state: &Arc<AppState>, request: &Request) -> Response<Cursor<Vec<u8>>> {
    let session_id = extract_session_id(request);
    
    match (get_cart_items(&app_state.db_pool, &session_id), 
           get_all_products(&app_state.db_pool)) {
        (Ok(cart_items), Ok(products)) => {
            // Map cart items with product details
            let mut enriched_cart = Vec::new();
            
            for item in cart_items {
                if let Some(product) = products.iter()
                    .find(|p| p.id == item.product_id) {
                    enriched_cart.push(CartItem::new(
                        item.product_id,
                        product.name.clone(),
                        product.sale_price,
                        item.quantity,
                    ));
                }
            }
            
            let html = render_cart(enriched_cart);
            html_response(200, "Cart - Tapeo", &html)
        }
        _ => html_response(500, "Error", "Failed to load cart"),
    }
}

/// Checkout page - checkout form.
pub fn checkout(app_state: &Arc<AppState>, request: &Request) -> Response<Cursor<Vec<u8>>> {
    let session_id = extract_session_id(request);
    
    // Get cart items
    let cart_items = match get_cart_items(&app_state.db_pool, &session_id) {
        Ok(items) => items,
        Err(_) => return html_response(500, "Error", "Failed to load cart"),
    };
    
    // Get all products to map IDs to names/prices
    let products = match get_all_products(&app_state.db_pool) {
        Ok(p) => p,
        Err(_) => return html_response(500, "Error", "Failed to load products"),
    };
    
    // Create enriched cart
    let mut enriched_cart = Vec::new();
    for item in cart_items {
        if let Some(product) = products.iter()
            .find(|p| p.id == item.product_id) {
            enriched_cart.push(CartItem::new(
                item.product_id,
                product.name.clone(),
                product.sale_price,
                item.quantity,
            ));
        }
    }
    
    // Generate CSRF token
    let csrf_token = crate::middleware::generate_csrf_token();
    
    let html = render_checkout(enriched_cart, &csrf_token, None);
    html_response(200, "Checkout - Tapeo", &html)
}

/// Create a new order.
pub fn create_order(app_state: &Arc<AppState>, request: &mut Request) -> Response<Cursor<Vec<u8>>> {
    // Read request body
    let body_len = request
        .headers()
        .iter()
        .find(|h| h.field.as_str() == "Content-Length")
        .and_then(|h| h.value.as_str().parse::<usize>().ok())
        .unwrap_or(0);
    
    let mut body = vec![0u8; body_len];
    let _ = request.as_reader().read(&mut body);
    
    // Parse form data
    let form_data = parse_form_data(&body);
    
    // Extract parameters
    let customer_name = form_data.get("name").map(|s| s.as_str()).unwrap_or("");
    let customer_phone = form_data.get("phone").map(|s| s.as_str()).unwrap_or("");
    let pickup_time_str = form_data.get("pickup_time").map(|s| s.as_str()).unwrap_or("");
    let notes = form_data.get("notes").cloned();
    
    // Parse pickup time
    let pickup_time = match parse_pickup_time(pickup_time_str) {
        Some(t) => t,
        None => {
            let csrf_token = crate::middleware::generate_csrf_token();
            return html_response_with_body(
                400,
                "Bad Request",
                &render_checkout(Vec::new(), &csrf_token, Some("Invalid pickup time format")),
            );
        }
    };
    
    // Validate customer input
    if let Err(e) = crate::utils::validate_customer_input(
        customer_name,
        customer_phone,
        &pickup_time,
        notes.as_deref(),
    ) {
        let csrf_token = crate::middleware::generate_csrf_token();
        return html_response_with_body(
            400,
            "Validation Error",
            &render_checkout(Vec::new(), &csrf_token, Some(&e)),
        );
    }
    
    // Get cart items
    let session_id = extract_session_id(&request);
    let cart_items = match get_cart_items(&app_state.db_pool, &session_id) {
        Ok(items) => items,
        Err(_) => return html_response(500, "Error", "Failed to load cart"),
    };
    
    if cart_items.is_empty() {
        let csrf_token = crate::middleware::generate_csrf_token();
        return html_response_with_body(
            400,
            "Bad Request",
            &render_checkout(Vec::new(), &csrf_token, Some("Your cart is empty")),
        );
    }
    
    // Validate products exist and are available
    let products = match get_all_products(&app_state.db_pool) {
        Ok(p) => p,
        Err(_) => return html_response(500, "Error", "Failed to load products"),
    };
    
    let product_map: HashMap<i32, &Product> = 
        products.iter().map(|p| (p.id, p)).collect();
    
    // Check products exist, are available, and get prices
    let mut order_items = Vec::new();
    
    for cart_item in &cart_items {
        let product = match product_map.get(&cart_item.product_id) {
            Some(p) => p,
            None => {
                let csrf_token = crate::middleware::generate_csrf_token();
                return html_response_with_body(
                    400,
                    "Bad Request",
                    &render_checkout(Vec::new(), &csrf_token, 
                        Some(&format!("Product {} is no longer available", cart_item.product_id))),
                );
            }
        };
        
        if !product.available {
            let csrf_token = crate::middleware::generate_csrf_token();
            return html_response_with_body(
                400,
                "Bad Request",
                &render_checkout(Vec::new(), &csrf_token, 
                    Some(&format!("Product '{}' is currently unavailable", product.name))),
            );
        }
        
        let unit_price = product.sale_price;
        let unit_cost = product.unit_cost;
        let quantity = cart_item.quantity;
        
        order_items.push(OrderItem {
            id: 0,
            order_id: 0,
            product_id: product.id,
            product_name: product.name.clone(),
            quantity,
            unit_price,
            cost_at_order: unit_cost,
        });
    }
    
    // Generate order number
    let order_number = generate_order_number();
    
    // Create order in database
    match create_order_in_db(
        &app_state.db_pool,
        &order_number,
        customer_name,
        customer_phone,
        &pickup_time,
        notes.as_deref(),
        &order_items,
    ) {
        Ok(_order_id) => {
            // Clear cart after successful order
            let _ = clear_cart(&app_state.db_pool, &session_id);
            
            // Return confirmation with order number
            let html = format!(
                r#"<h2>Order Confirmed!</h2>
<article class="order-summary">
    <h3>Order Number: {}</h3>
    <p>Thank you! Your order is scheduled for pickup at:</p>
    <time datetime="{}">{}</time>
    <p><a href="/menu" class="btn">Place Another Order</a></p>
</article>"#,
                order_number,
                pickup_time.to_rfc3339(),
                pickup_time.format("%A, %B %d, %Y at %I:%M %p")
            );
            
            html_response(200, "Order Confirmed", &html)
        }
        Err(e) => {
            tracing::error!("Failed to create order: {}", e);
            let csrf_token = crate::middleware::generate_csrf_token();
            html_response_with_body(
                500,
                "Order Failed",
                &render_checkout(order_items.into_iter().map(|i| CartItem::new(
                    i.product_id,
                    i.product_name,
                    i.unit_price,
                    i.quantity,
                )).collect(), &csrf_token, Some("Failed to create order. Please try again.")),
            )
        }
    }
}

/// Order confirmation page.
pub fn order_confirmation(app_state: &Arc<AppState>, _request: &Request, order_number: &str) -> Response<Cursor<Vec<u8>>> {
    match get_order_by_number(&app_state.db_pool, order_number) {
        Ok(Some((order, items))) => {
            let html = render_order_confirmation(&order, &items);
            html_response(200, "Order Confirmation - Tapeo", &html)
        }
        Ok(None) => html_response(404, "Not Found", "Order not found"),
        Err(e) => {
            tracing::error!("Failed to load order: {}", e);
            html_response(500, "Error", "Failed to load order")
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

/// Extract session ID from request cookie
fn extract_session_id(request: &Request) -> String {
    let cookie_value = request
        .headers()
        .iter()
        .find(|h| h.field.as_str() == "Cookie")
        .and_then(|h| {
            h.value.as_str()
                .split(';')
                .find_map(|part| {
                    let part = part.trim();
                    if part.starts_with("session_cart=") {
                        part.strip_prefix("session_cart=").map(|s| s.trim())
                    } else {
                        None
                    }
                })
        });

    match cookie_value {
        Some(v) => v.to_string(),
        None => crate::utils::generate_session_token(),
    }
}

/// Parse pickup time from form data
fn parse_pickup_time(s: &str) -> Option<DateTime<Utc>> {
    // Handle ISO format from datetime input: 2024-01-15T14:30
    let parts: Vec<&str> = s.split('T').collect();
    if parts.len() == 2 {
        let date_parts: Vec<&str> = parts[0].split('-').collect();
        let time_parts: Vec<&str> = parts[1].split(':').collect();
        
        if date_parts.len() >= 3 && time_parts.len() >= 2 {
            if let (Ok(year), Ok(month), Ok(day), Ok(hour), Ok(minute)) = (
                date_parts[0].parse::<i32>(),
                date_parts[1].parse::<u32>(),
                date_parts[2].parse::<u32>(),
                time_parts[0].parse::<u32>(),
                time_parts[1].parse::<u32>(),
            ) {
                let naive_date = NaiveDate::from_ymd_opt(year, month, day)?;
                let _naive_time = NaiveTime::from_hms_opt(hour, minute, 0)?;
                let naive_datetime = naive_date.and_hms_opt(hour, minute, 0)?;
                return Some(DateTime::from_naive_utc_and_offset(naive_datetime, Utc));
            }
        }
    }
    
    None
}

/// Generate a unique order number
fn generate_order_number() -> String {
    use rand::Rng;
    
    let timestamp = Utc::now().timestamp();
    let random: u32 = rand::thread_rng().gen_range(1000..9999);
    
    format!("ORD-{:010}-{:04}", timestamp, random)
}

// -----------------------------------------------------------------------------
// Database functions
// -----------------------------------------------------------------------------

fn get_all_categories_with_products(pool: &DbPool) -> Result<Vec<crate::models::CategoryWithProducts>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    // Get all categories ordered by display_order
    let category_rows = conn.query(
        "SELECT id, name, description, display_order, created_at 
         FROM categories ORDER BY display_order, id",
        &[],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    let mut categories = Vec::new();
    
    for cat_row in category_rows {
        let id: i32 = cat_row.get("id");
        let name: String = cat_row.get("name");
        let description: Option<String> = cat_row.get("description");
        let display_order: i32 = cat_row.get("display_order");
        let created_at: DateTime<Utc> = cat_row.get::<_, Option<DateTime<Utc>>>("created_at").unwrap_or_else(|| Utc::now());
        
        let category = crate::models::Category {
            id,
            name,
            description,
            display_order,
            created_at,
        };
        
        // Get products for this category
        let product_rows = conn.query(
            "SELECT p.id, p.category_id, p.name, p.description, 
                    p.unit_cost::text, p.sale_price::text, 
                    p.available, p.display_order, p.created_at
             FROM products p 
             WHERE p.category_id = $1 AND p.available = true
             ORDER BY p.display_order, p.id",
            &[&id],
        ).map_err(|e| format!("Query error: {}", e))?;
        
        let mut products = Vec::new();
        for prod_row in product_rows {
            let unit_cost_str: String = prod_row.get("unit_cost");
            let sale_price_str: String = prod_row.get("sale_price");
            
            let unit_cost = rust_decimal::Decimal::from_str(&unit_cost_str)
                .unwrap_or(rust_decimal::Decimal::ZERO);
            let sale_price = rust_decimal::Decimal::from_str(&sale_price_str)
                .unwrap_or(rust_decimal::Decimal::ZERO);
            
            let product = Product {
                id: prod_row.get("id"),
                category_id: prod_row.get("category_id"),
                category_name: None,
                name: prod_row.get("name"),
                description: prod_row.get("description"),
                unit_cost,
                sale_price,
                available: prod_row.get("available"),
                display_order: prod_row.get("display_order"),
                created_at: prod_row.get::<_, Option<DateTime<Utc>>>("created_at").unwrap_or_else(|| Utc::now()),
            };
            
            products.push(product);
        }
        
        categories.push(crate::models::CategoryWithProducts::new(category, products));
    }
    
    Ok(categories)
}

fn get_all_products(pool: &DbPool) -> Result<Vec<Product>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let rows = conn.query(
        "SELECT p.id, p.category_id, p.name, p.description, 
                p.unit_cost::text, p.sale_price::text, 
                p.available, p.display_order, p.created_at
         FROM products p 
         ORDER BY p.category_id, p.display_order, p.id",
        &[],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    let mut products = Vec::new();
    
    for row in rows {
        let unit_cost_str: String = row.get("unit_cost");
        let sale_price_str: String = row.get("sale_price");
        
        let unit_cost = rust_decimal::Decimal::from_str(&unit_cost_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        let sale_price = rust_decimal::Decimal::from_str(&sale_price_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        
        products.push(Product {
            id: row.get("id"),
            category_id: row.get("category_id"),
            category_name: None,
            name: row.get("name"),
            description: row.get("description"),
            unit_cost,
            sale_price,
            available: row.get("available"),
            display_order: row.get("display_order"),
            created_at: row.get::<_, Option<DateTime<Utc>>>("created_at").unwrap_or_else(|| Utc::now()),
        });
    }
    
    Ok(products)
}

fn get_cart_items(pool: &DbPool, session_id: &str) -> Result<Vec<CartItem>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    let rows = conn.query(
        "SELECT ci.product_id, ci.quantity, p.name, p.sale_price::text
         FROM cart_items ci
         JOIN products p ON ci.product_id = p.id
         WHERE ci.session_id = $1
         ORDER BY ci.created_at",
        &[&session_id],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    let mut items = Vec::new();
    
    for row in rows {
        let sale_price_str: String = row.get("sale_price");
        let sale_price = rust_decimal::Decimal::from_str(&sale_price_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        
        items.push(CartItem::new(
            row.get("product_id"),
            row.get("name"),
            sale_price,
            row.get("quantity"),
        ));
    }
    
    Ok(items)
}

fn clear_cart(pool: &DbPool, session_id: &str) -> Result<(), String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    conn.execute(
        "DELETE FROM cart_items WHERE session_id = $1",
        &[&session_id],
    ).map_err(|e| format!("Delete error: {}", e))?;
    
    Ok(())
}

fn add_to_cart(pool: &DbPool, session_id: &str, product_id: i32, quantity: u32) -> Result<(), String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    // Check if item exists
    let existing = conn.query_opt(
        "SELECT quantity FROM cart_items WHERE session_id = $1 AND product_id = $2",
        &[&session_id, &product_id],
    ).map_err(|e| format!("Query error: {}", e))?;
    
    if let Some(row) = existing {
        let current_qty: i32 = row.get("quantity");
        conn.execute(
            "UPDATE cart_items SET quantity = $1, updated_at = NOW() WHERE session_id = $2 AND product_id = $3",
            &[&(current_qty + quantity as i32), &session_id, &product_id],
        ).map_err(|e| format!("Update error: {}", e))?;
    } else {
        conn.execute(
            "INSERT INTO cart_items (session_id, product_id, quantity) VALUES ($1, $2, $3)",
            &[&session_id, &product_id, &(quantity as i32)],
        ).map_err(|e| format!("Insert error: {}", e))?;
    }
    
    Ok(())
}

fn update_cart_item_quantity(pool: &DbPool, session_id: &str, product_id: i32, quantity: u32) -> Result<(), String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    if quantity == 0 {
        conn.execute(
            "DELETE FROM cart_items WHERE session_id = $1 AND product_id = $2",
            &[&session_id, &product_id],
        ).map_err(|e| format!("Delete error: {}", e))?;
    } else {
        conn.execute(
            "UPDATE cart_items SET quantity = $1, updated_at = NOW() WHERE session_id = $2 AND product_id = $3",
            &[&(quantity as i32), &session_id, &product_id],
        ).map_err(|e| format!("Update error: {}", e))?;
    }
    
    Ok(())
}

fn create_order_in_db(
    pool: &DbPool,
    order_number: &str,
    customer_name: &str,
    customer_phone: &str,
    pickup_time: &DateTime<Utc>,
    notes: Option<&str>,
    items: &[OrderItem],
) -> Result<i64, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    // Begin transaction
    let mut tx = conn.transaction().map_err(|e| format!("Transaction error: {}", e))?;
    
    // Insert order
    let order_id: i64 = tx.query_one(
        "INSERT INTO orders (order_number, customer_name, customer_phone, pickup_time, notes)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
        &[&order_number, &customer_name, &customer_phone, &pickup_time, &notes],
    ).map_err(|e| format!("Order insert error: {}", e))?.get("id");
    
    // Insert order items
    for item in items {
        tx.execute(
            "INSERT INTO order_items (order_id, product_id, product_name, quantity, unit_price, cost_at_order)
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[
                &order_id,
                &item.product_id,
                &item.product_name,
                &(item.quantity as i32),
                &item.unit_price.to_string(),
                &item.cost_at_order.to_string(),
            ],
        ).map_err(|e| format!("Order item insert error: {}", e))?;
    }
    
    tx.commit().map_err(|e| format!("Commit error: {}", e))?;
    
    Ok(order_id)
}

fn get_order_by_number(pool: &DbPool, order_number: &str) -> Result<Option<(Order, Vec<OrderItem>)>, String> {
    let mut conn = pool.get().map_err(|e| format!("Pool error: {}", e))?;
    
    // Get order
    let order_row = conn.query_opt(
        "SELECT id, order_number, customer_name, customer_phone, pickup_time, 
                notes, status, created_at, updated_at
         FROM orders WHERE order_number = $1",
        &[&order_number],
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
        
        // Get order items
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

// -----------------------------------------------------------------------------
// HTML rendering
// -----------------------------------------------------------------------------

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
        <h1><a href="/menu">Tapeo</a></h1>
        <nav>
            <a href="/menu">Menu</a>
            <a href="/cart">Cart</a>
            <a href="/admin/login">Staff Login</a>
        </nav>
    </header>
    <main>{}</main>
    <footer>
        <p>&copy; {} Tapeo. All rights reserved.</p>
    </footer>
</body>
</html>"#,
        title,
        body,
        Utc::now().year()
    );

    Response::new(
        tiny_http::StatusCode(status),
        vec![Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap()],
        Cursor::new(html.clone().into_bytes()),
        Some(html.len()),
        None,
    )
}

fn html_response_with_body(status: u16, title: &str, body: &str) -> Response<Cursor<Vec<u8>>> {
    html_response(status, title, body)
}

fn html_response_redirect(status: u16, location: &str, _title: &str, message: &str) -> Response<Cursor<Vec<u8>>> {
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta http-equiv="refresh" content="0;url={}">
    <title>Redirecting</title>
    <link rel="stylesheet" href="/static/css/style.css">
</head>
<body>
    <p>{}</p>
    <p><a href="{}">Click here</a> if not redirected.</p>
</body>
</html>"#,
        location, message, location
    );

    Response::new(
        tiny_http::StatusCode(status),
        vec![
            Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap(),
            Header::from_bytes(&b"Location"[..], location.as_bytes()).unwrap(),
        ],
        Cursor::new(html.clone().into_bytes()),
        Some(html.len()),
        None,
    )
}

fn render_menu(categories: Vec<crate::models::CategoryWithProducts>) -> String {
    let mut html = String::new();
    
    if categories.is_empty() {
        html.push_str("<p>Menu coming soon...</p>");
    } else {
        for cat in &categories {
            html.push_str(&format!(
                r#"<section class="category">
    <h2>{}</h2>
</section>"#,
                html_escape(&cat.category.name)
            ));
            
            for product in &cat.products {
                html.push_str(&format!(
                    r#"    <article class="product">
        <h3>{}</h3>
        <p>{}</p>
        <p class="price">${}</p>
        <form action="/cart/add" method="post">
            <input type="hidden" name="product_id" value="{}">
            <label for="qty-{}">Quantity:</label>
            <input type="number" id="qty-{}" name="quantity" value="1" min="1">
            <button type="submit">Add to Cart</button>
        </form>
    </article>"#,
                    html_escape(&product.name),
                    product.description.as_ref().map(|d| html_escape(d)).unwrap_or_default(),
                    product.sale_price,
                    product.id,
                    product.id,
                    product.id
                ));
            }
        }
    }
    
    html
}

fn render_cart(items: Vec<CartItem>) -> String {
    let mut html = String::new();
    
    if items.is_empty() {
        html.push_str("<p>Your cart is empty. <a href=\"/menu\">Browse the menu</a>.</p>");
    } else {
        html.push_str("<h2>Your Cart</h2>");
        
        let mut total = rust_decimal::Decimal::ZERO;
        
        for item in &items {
            let item_total = item.unit_price * rust_decimal::Decimal::from(item.quantity);
            total += item_total;
            
            html.push_str(&format!(
                r#"<article class="cart-item">
    <h3>{}</h3>
    <div class="quantity-controls">
        <button class="decrease" data-id="{}">−</button>
        <span>{} x ${}</span>
        <button class="increase" data-id="{}">+</button>
    </div>
    <span class="item-total">${}</span>
</article>"#,
                html_escape(&item.product_name),
                item.product_id,
                item.quantity,
                item.unit_price,
                item.product_id,
                item_total
            ));
        }
        
        html.push_str(&format!(
            r#"<div class="cart-total">
    <p>Total: <strong>${}</strong></p>
</div>
<a href="/checkout" class="btn">Proceed to Checkout</a>"#,
            total
        ));
    }
    
    html
}

fn render_checkout(items: Vec<CartItem>, csrf_token: &str, error: Option<&str>) -> String {
    if items.is_empty() {
        return format!(
            r#"<p>Your cart is empty. <a href="/menu">Browse the menu</a>.</p>"#
        );
    }
    
    let mut html = "<h2>Checkout</h2>".to_string();
    
    if let Some(err) = error {
        html.push_str(&format!(
            r#"<div class="error">
    <p><strong>Error:</strong> {}</p>
</div>"#,
            html_escape(err)
        ));
    }
    
    // Display cart items
    html.push_str("<div class=\"cart-summary\"><h3>Your Order</h3>");
    let mut total = rust_decimal::Decimal::ZERO;
    
    for item in &items {
        let item_total = item.unit_price * rust_decimal::Decimal::from(item.quantity);
        total += item_total;
        
        html.push_str(&format!(
            r#"<div class="cart-item">
    <span>{}</span>
    <span>{} x ${} = ${}</span>
</div>"#,
            html_escape(&item.product_name),
            item.quantity,
            item.unit_price,
            item_total
        ));
    }
    
    html.push_str(&format!(
        r#"<div class="total">
    <p><strong>Total: ${}</strong></p>
</div></div>

<form action="/order" method="post" class="checkout-form">
    <input type="hidden" name="_csrf_token" value="{}">
    
    <div class="form-group">
        <label for="name">Your Name *</label>
        <input type="text" id="name" name="name" required>
    </div>
    
    <div class="form-group">
        <label for="phone">Phone Number *</label>
        <input type="tel" id="phone" name="phone" required>
    </div>
    
    <div class="form-group">
        <label for="pickup_time">Pickup Time *</label>
        <input type="datetime-local" id="pickup_time" name="pickup_time" required>
    </div>
    
    <div class="form-group">
        <label for="notes">Special Instructions (optional)</label>
        <textarea id="notes" name="notes" rows="3"></textarea>
    </div>
    
    <button type="submit" class="btn">Place Order</button>
</form>"#,
        total,
        html_escape(csrf_token)
    ));
    
    html
}

fn render_order_confirmation(order: &Order, items: &[OrderItem]) -> String {
    // Calculate total from items
    let total: rust_decimal::Decimal = items.iter()
        .map(|i| i.unit_price * rust_decimal::Decimal::from(i.quantity))
        .fold(rust_decimal::Decimal::ZERO, |a, b| a + b);
    
    let notes_html = order.notes.as_ref()
        .map(|n| format!("<div class=\"notes\"><h4>Notes:</h4><p>{}</p></div>", html_escape(n)))
        .unwrap_or_default();
    
    let mut html = format!(
        r#"<h2>Order Confirmed!</h2>
<article class="order-summary">
    <h3>Order Number: {}</h3>
    <p>Thank you, {}!</p>
    <p>Your order is scheduled for pickup at:</p>
    <time datetime="{}">{}</time>
    
    <h4>Items:</h4>
    <ul>"#,
        html_escape(&order.order_number),
        html_escape(&order.customer_name),
        order.pickup_time.to_rfc3339(),
        order.pickup_time.format("%A, %B %d, %Y at %I:%M %p")
    );
    
    for item in items {
        let item_total = item.unit_price * rust_decimal::Decimal::from(item.quantity);
        html.push_str(&format!(
            r#"<li>
        <span>{} x {}: ${}</span>
    </li>"#,
            html_escape(&item.product_name),
            item.quantity,
            item_total
        ));
    }
    
    html.push_str(&format!(
        r#"</ul>
    
    <p class="total">
        <strong>Total: ${}</strong>
    </p>
    
    {}
    
    <p><a href="/menu" class="btn">Place Another Order</a></p>
</article>"#,
        total,
        notes_html
    ));
    
    html
}
