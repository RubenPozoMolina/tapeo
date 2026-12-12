 //! Product and category models.
//!
//! Defines the menu structure including categories, products, and cart items.

use chrono::DateTime;
use std::str::FromStr;
use chrono::Utc;

/// Product category
#[derive(Debug, Clone)]
pub struct Category {
    pub id: i32,
    pub name: String,
    pub description: Option<String>,
    pub display_order: i32,
    pub created_at: DateTime<Utc>,
}

impl Category {
    /// Create a category from a database row
    pub fn from_row(row: &postgres::Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            description: row.get("description"),
            display_order: row.get("display_order"),
            created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        }
    }
}

/// A menu product
#[derive(Debug, Clone)]
pub struct Product {
    pub id: i32,
    pub category_id: i32,
    pub category_name: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub unit_cost: rust_decimal::Decimal,
    pub sale_price: rust_decimal::Decimal,
    pub available: bool,
    pub display_order: i32,
    pub created_at: DateTime<Utc>,
}

impl Product {
    /// Create a product from a database row
    pub fn from_row(row: &postgres::Row) -> Self {
        // Note: Decimal values are read as strings from PostgreSQL and converted
        let unit_cost_str: String = row.get("unit_cost");
        let sale_price_str: String = row.get("sale_price");
        
        let unit_cost = rust_decimal::Decimal::from_str(&unit_cost_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        let sale_price = rust_decimal::Decimal::from_str(&sale_price_str)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        
        Self {
            id: row.get("id"),
            category_id: row.get("category_id"),
            category_name: row.get("category_name"),
            name: row.get("name"),
            description: row.get("description"),
            unit_cost,
            sale_price,
            available: row.get("available"),
            display_order: row.get("display_order"),
            created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        }
    }

    /// Calculate the margin (revenue - cost) for this product
    pub fn margin(&self) -> rust_decimal::Decimal {
        self.sale_price - self.unit_cost
    }

    /// Check if the product is available for ordering
    pub fn is_available(&self) -> bool {
        self.available
    }
}

/// An item in a shopping cart
#[derive(Debug, Clone)]
pub struct CartItem {
    pub product_id: i32,
    pub product_name: String,
    pub unit_price: rust_decimal::Decimal,
    pub quantity: u32,
}

impl CartItem {
    /// Create a new cart item
    pub fn new(product_id: i32, product_name: String, unit_price: rust_decimal::Decimal, quantity: u32) -> Self {
        Self {
            product_id,
            product_name,
            unit_price,
            quantity,
        }
    }

    /// Calculate the total price for this item
    pub fn total(&self) -> rust_decimal::Decimal {
        self.unit_price * rust_decimal::Decimal::from(self.quantity)
    }
}

/// Category with its products for display
#[derive(Debug, Clone)]
pub struct CategoryWithProducts {
    pub category: Category,
    pub products: Vec<Product>,
}

impl CategoryWithProducts {
    /// Create a category with its products
    pub fn new(category: Category, products: Vec<Product>) -> Self {
        Self { category, products }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_product_margin() {
        let product = Product {
            id: 1,
            category_id: 1,
            category_name: Some("Test".to_string()),
            name: "Test Product".to_string(),
            description: None,
            unit_cost: rust_decimal::Decimal::from_str("5.00").unwrap(),
            sale_price: rust_decimal::Decimal::from_str("8.00").unwrap(),
            available: true,
            display_order: 0,
            created_at: Utc::now(),
        };

        assert_eq!(product.margin(), rust_decimal::Decimal::from_str("3.00").unwrap());
    }

    #[test]
    fn test_cart_item_total() {
        let item = CartItem::new(
            1,
            "Burger".to_string(),
            rust_decimal::Decimal::from_str("5.00").unwrap(),
            3,
        );

        assert_eq!(item.total(), rust_decimal::Decimal::from_str("15.00").unwrap());
    }
}
