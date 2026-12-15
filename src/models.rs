//! Domain models for the Tapeo application.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: i32,
    pub name: String,
    pub description: Option<String>,
    pub price: Decimal,
    pub available: bool,
    pub category_id: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: i32,
    pub name: String,
    pub display_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Order {
    pub id: Option<i32>,
    pub order_number: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: String,
    pub total: Decimal,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItem {
    pub product_id: i32,
    pub product_name: String,
    pub quantity: i32,
    pub price: Decimal,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CreateOrder {
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: String,
    pub items: Vec<OrderItemInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct OrderItemInput {
    pub product_id: i32,
    pub quantity: i32,
}
