//! Order model
//! 
//! Represents customer orders and their items.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Order status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    Received,
    Preparing,
    Ready,
    Delivered,
    Cancelled,
}

impl std::fmt::Display for OrderStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderStatus::Received => write!(f, "received"),
            OrderStatus::Preparing => write!(f, "preparing"),
            OrderStatus::Ready => write!(f, "ready"),
            OrderStatus::Delivered => write!(f, "delivered"),
            OrderStatus::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::str::FromStr for OrderStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "received" => Ok(OrderStatus::Received),
            "preparing" => Ok(OrderStatus::Preparing),
            "ready" => Ok(OrderStatus::Ready),
            "delivered" => Ok(OrderStatus::Delivered),
            "cancelled" => Ok(OrderStatus::Cancelled),
            _ => Err(format!("Invalid order status: {}", s)),
        }
    }
}

/// Customer order
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub order_number: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: chrono::DateTime<chrono::Utc>,
    pub notes: Option<String>,
    pub status: OrderStatus,
    pub total_revenue: rust_decimal::Decimal,
    pub total_cost: rust_decimal::Decimal,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub items: Vec<OrderItem>,
}

/// Individual order item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItem {
    pub id: Uuid,
    pub order_id: Uuid,
    pub product_id: Uuid,
    pub product_name: Option<String>,
    pub quantity: i32,
    pub unit_price: rust_decimal::Decimal,
    pub unit_cost: rust_decimal::Decimal,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl OrderItem {
    /// Calculate line total (price)
    pub fn line_total(&self) -> rust_decimal::Decimal {
        self.unit_price * rust_decimal::Decimal::from(self.quantity)
    }

    /// Calculate line cost
    pub fn line_cost(&self) -> rust_decimal::Decimal {
        self.unit_cost * rust_decimal::Decimal::from(self.quantity)
    }
}

/// Request body for creating an order
#[derive(Debug, Deserialize)]
pub struct CreateOrderRequest {
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: String,
    pub notes: Option<String>,
    pub items: Vec<OrderItemInput>,
}

/// Individual item in order creation request
#[derive(Debug, Deserialize)]
pub struct OrderItemInput {
    pub product_id: String,
    pub quantity: i32,
}

/// Request body for updating order status
#[derive(Debug, Deserialize)]
pub struct UpdateOrderStatusRequest {
    pub status: String,
}
