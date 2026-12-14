//! Data models for Tapeo application

use serde::{Deserialize, Serialize};
use rust_decimal::Decimal;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: i32,
    pub name: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: i32,
    pub category_id: i32,
    pub name: String,
    pub description: Option<String>,
    pub price: Decimal,
    pub cost: Decimal,
    pub available: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: i32,
    pub username: String,
    pub password_hash: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OrderStatus {
    Received,
    Preparing,
    Ready,
    Delivered,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct Order {
    pub id: i32,
    pub order_number: String,
    pub customer_name: String,
    pub phone: String,
    pub pickup_time: String,
    pub notes: Option<String>,
    pub status: OrderStatus,
    pub created_at: String,
    pub total_cost: Decimal,
    pub total_revenue: Decimal,
    pub total_margin: Decimal,
}

#[derive(Debug, Clone)]
pub struct OrderItem {
    pub id: i32,
    pub order_id: i32,
    pub product_id: i32,
    pub product_name: String,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub cost: Decimal,
    pub margin: Decimal,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub user_id: i32,
    pub csrf_token: String,
    pub expires_at: String,
}

impl Session {
    pub fn is_expired(&self) -> bool {
        false // Simplified for demo
    }
}

#[derive(Debug, Clone)]
pub struct DailyReport {
    pub date: String,
    pub total_cost: Decimal,
    pub total_revenue: Decimal,
    pub total_margin: Decimal,
    pub order_count: i64,
}

#[derive(Debug, Clone)]
pub struct ProductReport {
    pub product_id: i32,
    pub product_name: String,
    pub quantity_sold: i64,
    pub total_revenue: Decimal,
    pub total_cost: Decimal,
    pub total_margin: Decimal,
}

#[derive(Debug, Clone)]
pub struct CategoryReport {
    pub category_id: i32,
    pub category_name: String,
    pub total_items: i64,
    pub total_revenue: Decimal,
    pub total_cost: Decimal,
    pub total_margin: Decimal,
}
