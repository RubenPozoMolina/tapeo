//! Order model for managing customer orders.
//!
//! Handles order creation, status transitions, and order items.

use std::str::FromStr;

use chrono::DateTime;
use chrono::Utc;
use thiserror::Error;

/// Errors related to order operations
#[derive(Debug, Error)]
pub enum OrderError {
    #[error("Product {0} not found")]
    ProductNotFound(i32),

    #[error("Product {0} is not available")]
    ProductNotAvailable(i32),

    #[error("Quantity must be positive")]
    InvalidQuantity,

    #[error("Pickup time must be in the future")]
    PickupTimeNotFuture,

    #[error("Order not found")]
    NotFound,

    #[error("Invalid status transition: {0} -> {1}")]
    InvalidStatusTransition(String, String),
}

/// Possible order statuses
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderStatus {
    Received,
    Preparing,
    Ready,
    Delivered,
    Cancelled,
}

impl OrderStatus {
    /// Convert to database string
    pub fn as_str(&self) -> &'static str {
        match self {
            OrderStatus::Received => "received",
            OrderStatus::Preparing => "preparing",
            OrderStatus::Ready => "ready",
            OrderStatus::Delivered => "delivered",
            OrderStatus::Cancelled => "cancelled",
        }
    }

    /// Parse from database string
    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "received" => OrderStatus::Received,
            "preparing" => OrderStatus::Preparing,
            "ready" => OrderStatus::Ready,
            "delivered" => OrderStatus::Delivered,
            "cancelled" => OrderStatus::Cancelled,
            _ => return None,
        })
    }

    /// Get all possible statuses as strings
    pub fn all() -> Vec<String> {
        vec![
            "received".to_string(),
            "preparing".to_string(),
            "ready".to_string(),
            "delivered".to_string(),
            "cancelled".to_string(),
        ]
    }

    /// Get allowed next statuses for a given status
    pub fn allowed_transitions(&self) -> Vec<String> {
        match self {
            OrderStatus::Received => vec!["preparing".to_string(), "cancelled".to_string()],
            OrderStatus::Preparing => vec!["ready".to_string(), "cancelled".to_string()],
            OrderStatus::Ready => vec!["delivered".to_string(), "cancelled".to_string()],
            OrderStatus::Delivered => vec![],
            OrderStatus::Cancelled => vec![],
        }
    }
}

/// A customer order
#[derive(Debug, Clone)]
pub struct Order {
    pub id: i64,
    pub order_number: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: DateTime<Utc>,
    pub notes: Option<String>,
    pub status: OrderStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Order {
    /// Create a new order from database row
    pub fn from_row(row: &postgres::Row) -> Self {
        let status_str: String = row.get("status");
        let status = OrderStatus::from_str(&status_str)
            .unwrap_or(OrderStatus::Received);

        Self {
            id: row.get("id"),
            order_number: row.get("order_number"),
            customer_name: row.get("customer_name"),
            customer_phone: row.get("customer_phone"),
            pickup_time: row.get("pickup_time"),
            notes: row.get("notes"),
            status,
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }

    /// Validate order creation
    pub fn validate(
        customer_name: &str,
        customer_phone: &str,
        pickup_time: &DateTime<Utc>,
        notes: Option<&str>,
    ) -> Result<(), OrderError> {
        if customer_name.trim().is_empty() {
            return Err(OrderError::ProductNotFound(0)); // Using generic error for validation
        }

        if customer_phone.trim().is_empty() {
            return Err(OrderError::ProductNotFound(0));
        }

        // Check if pickup time is in the future
        let now = Utc::now();
        // Allow orders for now + up to 24 hours (reasonable pickup window)
        let max_pickup_time = now + chrono::Duration::hours(24);
        
        if *pickup_time < now {
            return Err(OrderError::PickupTimeNotFuture);
        }
        
        if *pickup_time > max_pickup_time {
            // Note: We don't error here, just log that the time is far in future
            tracing::warn!("Pickup time {} is more than 24 hours in the future", pickup_time);
        }

        _ = notes; // Notes are optional, no validation needed
        
        Ok(())
    }

    /// Validate if a status transition is allowed
    pub fn can_transition_to(&self, new_status: &OrderStatus) -> bool {
        self.status.allowed_transitions()
            .contains(&new_status.as_str().to_string())
    }
}

/// An item within an order
#[derive(Debug, Clone)]
pub struct OrderItem {
    pub id: i32,
    pub order_id: i64,
    pub product_id: i32,
    pub product_name: String,
    pub quantity: u32,
    pub unit_price: rust_decimal::Decimal,    // Sale price at order time
    pub cost_at_order: rust_decimal::Decimal, // Cost at order time
}

impl OrderItem {
    /// Create an order item from database row
    pub fn from_row(row: &postgres::Row) -> Self {
        // Note: Decimal values are read as strings from PostgreSQL and converted
        let unit_price_str: String = row.get("unit_price");
        let cost_at_order_str: String = row.get("cost_at_order");
        
        let unit_price = rust_decimal::Decimal::from_str(&unit_price_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        let cost_at_order = rust_decimal::Decimal::from_str(&cost_at_order_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        
        Self {
            id: row.get("id"),
            order_id: row.get("order_id"),
            product_id: row.get("product_id"),
            product_name: row.get("product_name"),
            quantity: row.get("quantity"),
            unit_price,
            cost_at_order,
        }
    }

    /// Calculate the revenue for this item
    pub fn revenue(&self) -> rust_decimal::Decimal {
        self.unit_price * rust_decimal::Decimal::from(self.quantity)
    }

    /// Calculate the cost for this item
    pub fn cost(&self) -> rust_decimal::Decimal {
        self.cost_at_order * rust_decimal::Decimal::from(self.quantity)
    }

    /// Calculate the margin for this item
    pub fn margin(&self) -> rust_decimal::Decimal {
        self.revenue() - self.cost()
    }
}

/// A full order with its items
#[derive(Debug, Clone)]
pub struct OrderWithItems {
    pub order: Order,
    pub items: Vec<OrderItem>,
}

impl OrderWithItems {
    /// Calculate total revenue for the order
    pub fn total_revenue(&self) -> rust_decimal::Decimal {
        self.items.iter().map(|item| item.revenue()).fold(
            rust_decimal::Decimal::ZERO,
            |acc, val| acc + val,
        )
    }

    /// Calculate total cost for the order
    pub fn total_cost(&self) -> rust_decimal::Decimal {
        self.items.iter().map(|item| item.cost()).fold(
            rust_decimal::Decimal::ZERO,
            |acc, val| acc + val,
        )
    }

    /// Calculate total margin for the order
    pub fn total_margin(&self) -> rust_decimal::Decimal {
        self.total_revenue() - self.total_cost()
    }
}

/// Cart item validation for order creation
#[derive(Debug, Clone)]
pub struct CartValidationItem {
    pub product_id: i32,
    pub quantity: u32,
}

/// Validated order data ready for database insertion
#[derive(Debug, Clone)]
pub struct ValidatedOrder {
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: DateTime<Utc>,
    pub notes: Option<String>,
    pub items: Vec<ValidatedOrderItem>,
}

#[derive(Debug, Clone)]
pub struct ValidatedOrderItem {
    pub product_id: i32,
    pub quantity: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_transitions() {
        let order = Order {
            id: 1,
            order_number: "ORD-001".to_string(),
            customer_name: "John".to_string(),
            customer_phone: "555-1234".to_string(),
            pickup_time: Utc::now() + chrono::Duration::hours(1),
            notes: None,
            status: OrderStatus::Received,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        assert!(order.can_transition_to(&OrderStatus::Preparing));
        assert!(order.can_transition_to(&OrderStatus::Cancelled));
        assert!(!order.can_transition_to(&OrderStatus::Ready));
        assert!(!order.can_transition_to(&OrderStatus::Delivered));
    }

    #[test]
    fn test_order_item_calculations() {
        let item = OrderItem {
            id: 1,
            order_id: 1,
            product_id: 1,
            product_name: "Burger".to_string(),
            quantity: 2,
            unit_price: rust_decimal::Decimal::from_str("5.00").unwrap(),
            cost_at_order: rust_decimal::Decimal::from_str("3.00").unwrap(),
        };

        assert_eq!(item.revenue(), rust_decimal::Decimal::from_str("10.00").unwrap());
        assert_eq!(item.cost(), rust_decimal::Decimal::from_str("6.00").unwrap());
        assert_eq!(item.margin(), rust_decimal::Decimal::from_str("4.00").unwrap());
    }

    #[test]
    fn test_all_status_strings() {
        let statuses = OrderStatus::all();
        assert_eq!(statuses.len(), 5);
        assert!(statuses.contains(&"received".to_string()));
        assert!(statuses.contains(&"delivered".to_string()));
        assert!(statuses.contains(&"cancelled".to_string()));
    }
}
