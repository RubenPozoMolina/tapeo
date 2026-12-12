//! Product and Category models
//! 
//! Represents menu items and their organization.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Menu category
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i32,
    pub active: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Menu item (product)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Uuid,
    pub category_id: Uuid,
    pub category_name: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub price: rust_decimal::Decimal,
    pub cost: rust_decimal::Decimal,
    pub available: bool,
    pub sort_order: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl Product {
    /// Calculate profit margin as percentage
    pub fn margin_percentage(&self) -> rust_decimal::Decimal {
        if self.price > rust_decimal::Decimal::ZERO {
            (self.price - self.cost) / self.price * rust_decimal::Decimal::from(100)
        } else {
            rust_decimal::Decimal::ZERO
        }
    }

    /// Calculate profit per unit
    pub fn margin_amount(&self) -> rust_decimal::Decimal {
        self.price - self.cost
    }
}
