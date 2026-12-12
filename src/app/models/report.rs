//! Report models
//! 
//! Data structures for financial reports.

use serde::{Deserialize, Serialize};
use rust_decimal::Decimal;

/// Summary of the entire report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportSummary {
    pub from_date: chrono::NaiveDate,
    pub to_date: chrono::NaiveDate,
    pub total_revenue: Decimal,
    pub total_cost: Decimal,
    pub total_margin: Decimal,
    pub margin_percentage: Decimal,
    pub order_count: i64,
}

/// Daily breakdown row
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportDay {
    pub date: chrono::NaiveDate,
    pub revenue: Decimal,
    pub cost: Decimal,
    pub margin: Decimal,
    pub order_count: i64,
}

/// Product breakdown row
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportProduct {
    pub product_id: uuid::Uuid,
    pub product_name: String,
    pub category_name: String,
    pub quantity_sold: i64,
    pub revenue: Decimal,
    pub cost: Decimal,
    pub margin: Decimal,
    pub margin_percentage: Decimal,
}

/// Category breakdown row
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportCategory {
    pub category_id: uuid::Uuid,
    pub category_name: String,
    pub revenue: Decimal,
    pub cost: Decimal,
    pub margin: Decimal,
    pub margin_percentage: Decimal,
    pub order_count: i64,
}

/// Full report with all breakdowns
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullReport {
    pub summary: ReportSummary,
    pub by_day: Vec<ReportDay>,
    pub by_product: Vec<ReportProduct>,
    pub by_category: Vec<ReportCategory>,
}
