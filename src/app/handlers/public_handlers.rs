//! Public area handlers
//! 
//! Handlers for customer-facing endpoints (no authentication required).

use std::collections::HashMap;
use crate::app::error::AppError;
use crate::app::templates::html;

/// Home page handler
pub fn index_handler(_path: &str, _query: &HashMap<String, Vec<String>>) -> Result<String, AppError> {
    let body = html::index_body();
    Ok(html::page("Tapeo - Welcome", &body))
}

/// Menu page handler
pub fn menu_handler(_path: &str, _query: &HashMap<String, Vec<String>>) -> Result<String, AppError> {
    let body = html::menu_body(&[]);
    Ok(html::page("Tapeo - Menu", &body))
}

/// Login page handler
pub fn login_page_handler(_path: &str, _query: &HashMap<String, Vec<String>>) -> Result<String, AppError> {
    let body = html::login_page(None);
    Ok(html::page("Tapeo - Login", &body))
}

/// Order confirmation handler
pub fn order_confirmation_handler(_path: &str, _query: &HashMap<String, Vec<String>>) -> Result<String, AppError> {
    let body = html::order_confirmation_html("ORD-001", "Thank you for your order!");
    Ok(html::page("Tapeo - Order Confirmed", &body))
}

/// Create order handler
pub fn create_order_handler(_path: &str, _query: &HashMap<String, Vec<String>>) -> Result<String, AppError> {
    let body = html::order_confirmation_html("ORD-NEW", "Order received!");
    Ok(html::page("Order Submitted", &body))
}

/// Order status check handler
pub fn order_status_handler(_path: &str, _query: &HashMap<String, Vec<String>>) -> Result<String, AppError> {
    let body = "<h1>Order Status</h1><p>Please provide your order number.</p>";
    Ok(html::page("Order Status", body))
}
