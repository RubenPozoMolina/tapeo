//! Domain models shared between the database layer, services and templates.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// A menu category (e.g. "Tapas", "Drinks").
#[derive(Debug, Clone, Serialize)]
pub struct Category {
    pub id: i32,
    pub name: String,
    pub description: String,
    pub display_order: i32,
    /// Hidden categories are removed from the public menu but keep existing.
    pub hidden: bool,
    /// Number of products in this category (for the management screen).
    pub product_count: i64,
}

/// A menu product with its cost and sale price.
#[derive(Debug, Clone, Serialize)]
pub struct Product {
    pub id: i32,
    pub category_id: i32,
    pub category_name: String,
    pub name: String,
    pub description: String,
    /// Decimal rendered as a plain string with two places in JSON.
    pub unit_cost: Decimal,
    pub sale_price: Decimal,
    pub available: bool,
    pub display_order: i32,
    /// Archived products are soft-deleted: hidden from the public menu and
    /// from the management list unless the archived filter is requested.
    pub archived: bool,
}

/// A category together with its products (used by the menu JSON endpoint).
#[derive(Debug, Clone, Serialize)]
pub struct CategoryWithProducts {
    pub category: Category,
    pub products: Vec<Product>,
}

/// Customer-supplied data for a new order.
#[derive(Debug, Clone, Deserialize)]
pub struct OrderSubmission {
    #[serde(default)]
    pub customer_name: String,
    #[serde(default)]
    pub customer_phone: String,
    /// ISO-8601 timestamp (e.g. `2026-12-15T13:30`) of the requested pickup.
    #[serde(default)]
    pub pickup_time: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub items: Vec<OrderItemInput>,
}

/// One line of an incoming order.
#[derive(Debug, Clone, Deserialize)]
pub struct OrderItemInput {
    pub product_id: i32,
    pub quantity: i32,
}

/// A confirmed order returned to the customer.
#[derive(Debug, Clone, Serialize)]
pub struct ConfirmedOrder {
    pub order_number: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: String,
    pub notes: String,
    pub total: Decimal,
    pub items: Vec<ConfirmedOrderItem>,
}

/// A confirmed order line item.
#[derive(Debug, Clone, Serialize)]
pub struct ConfirmedOrderItem {
    pub product_name: String,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub line_total: Decimal,
}

/// Order as listed in the administration area.
#[derive(Debug, Clone, Serialize)]
pub struct AdminOrder {
    pub id: i32,
    pub order_number: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub pickup_time: String,
    pub created_at: String,
    pub status: String,
    pub item_count: i64,
    pub total: Decimal,
}

/// Valid order statuses, in workflow order.
pub const ORDER_STATUSES: [&str; 5] = ["received", "preparing", "ready", "delivered", "cancelled"];

/// Totals triple used by cost reports.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct MoneyTotals {
    pub cost: Decimal,
    pub revenue: Decimal,
}

impl MoneyTotals {
    /// Margin = revenue − cost.
    pub fn margin(&self) -> Decimal {
        self.revenue - self.cost
    }
}

/// A row of the cost report, broken down by one dimension.
#[derive(Debug, Clone, Serialize)]
pub struct ReportRow {
    /// Label of the dimension: a date (`by_day`), a product name (`by_product`)
    /// or a category name (`by_category`).
    pub label: String,
    pub quantity: i64,
    pub cost: Decimal,
    pub revenue: Decimal,
}

impl ReportRow {
    pub fn margin(&self) -> Decimal {
        self.revenue - self.cost
    }
}

/// Full cost report for a date range.
#[derive(Debug, Clone, Serialize)]
pub struct CostReport {
    pub from: String,
    pub to: String,
    pub totals: MoneyTotals,
    pub by_day: Vec<ReportRow>,
    pub by_product: Vec<ReportRow>,
    pub by_category: Vec<ReportRow>,
}

/// Dashboard KPIs for the administration home.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DashboardStats {
    pub orders_today: i64,
    pub revenue_today: Decimal,
    pub cost_today: Decimal,
    pub open_orders: i64,
}

impl DashboardStats {
    pub fn margin_today(&self) -> Decimal {
        self.revenue_today - self.cost_today
    }
}

/// An authenticated staff member.
#[derive(Debug, Clone)]
pub struct StaffUser {
    pub id: i32,
    pub username: String,
}

/// Staff-supplied data when creating or editing a product.
///
/// All fields arrive as strings from forms/JSON and are validated by
/// `validation::validate_product_form` before touching the database.
#[derive(Debug, Clone, Default)]
pub struct ProductForm {
    pub name: String,
    pub description: String,
    pub category_id: String,
    pub unit_cost: String,
    pub sale_price: String,
    pub available: bool,
    pub display_order: String,
}

impl ProductForm {
    /// Builds a form from url-encoded form fields.
    pub fn from_form(form: &std::collections::HashMap<String, String>) -> Self {
        Self {
            name: form.get("name").cloned().unwrap_or_default(),
            description: form.get("description").cloned().unwrap_or_default(),
            category_id: form.get("category_id").cloned().unwrap_or_default(),
            unit_cost: form.get("unit_cost").cloned().unwrap_or_default(),
            sale_price: form.get("sale_price").cloned().unwrap_or_default(),
            available: matches!(form.get("available").map(String::as_str), Some("1") | Some("true") | Some("on")),
            display_order: form.get("display_order").cloned().unwrap_or_default(),
        }
    }
}

/// Staff-supplied data when creating, renaming or reordering a category.
#[derive(Debug, Clone, Default)]
pub struct CategoryForm {
    pub name: String,
    pub description: String,
    pub display_order: String,
}

impl CategoryForm {
    /// Builds a form from url-encoded form fields.
    pub fn from_form(form: &std::collections::HashMap<String, String>) -> Self {
        Self {
            name: form.get("name").cloned().unwrap_or_default(),
            description: form.get("description").cloned().unwrap_or_default(),
            display_order: form.get("display_order").cloned().unwrap_or_default(),
        }
    }
}

/// Filter options for the management product list.
#[derive(Debug, Clone, Default)]
pub struct ProductListQuery {
    /// Case-insensitive substring match on the product name.
    pub search: String,
    /// Filter by category id ("all" or empty means no filter).
    pub category_id: String,
    /// "available" / "unavailable" / "archived" / "" (default: non-archived).
    pub availability: String,
    /// Sort column: name, category, unit_cost, sale_price or margin.
    pub sort: String,
    /// Sort direction: "asc" or "desc".
    pub direction: String,
    /// 1-based page number.
    pub page: i64,
}