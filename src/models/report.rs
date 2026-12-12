//! Report models for cost analysis.
//!
//! Defines structures for various report types: by day, by product, by category.

use chrono::DateTime;
use chrono::Utc;
use serde::Serialize;

/// Report metadata
#[derive(Debug, Clone, Serialize)]
pub struct ReportInfo {
    pub title: String,
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub generated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub info: ReportInfo,
    pub data: ReportData,
}

/// Report data variants
#[derive(Debug, Clone, Serialize)]
pub enum ReportData {
    ByDay(Vec<ReportByDay>),
    ByProduct(Vec<ReportByProduct>),
    ByCategory(Vec<ReportByCategory>),
    ByIngredientGroup(Vec<ReportByIngredientGroup>),
}

/// Daily report row
#[derive(Debug, Clone, Serialize)]
pub struct ReportByDay {
    pub date: DateTime<Utc>,
    pub total_cost: rust_decimal::Decimal,
    pub total_revenue: rust_decimal::Decimal,
    pub total_margin: rust_decimal::Decimal,
    pub order_count: i64,
    pub total_items: i64,
}

/// Product report row
#[derive(Debug, Clone, Serialize)]
pub struct ReportByProduct {
    pub product_id: i32,
    pub product_name: String,
    pub category_name: Option<String>,
    pub units_sold: i64,
    pub total_cost: rust_decimal::Decimal,
    pub total_revenue: rust_decimal::Decimal,
    pub total_margin: rust_decimal::Decimal,
    pub avg_unit_price: rust_decimal::Decimal,
    pub avg_unit_cost: rust_decimal::Decimal,
}

/// Category report row
#[derive(Debug, Clone, Serialize)]
pub struct ReportByCategory {
    pub category_id: i32,
    pub category_name: String,
    pub products_count: i64,
    pub units_sold: i64,
    pub total_cost: rust_decimal::Decimal,
    pub total_revenue: rust_decimal::Decimal,
    pub total_margin: rust_decimal::Decimal,
}

/// Ingredient group report row (for manual groupings)
#[derive(Debug, Clone, Serialize)]
pub struct ReportByIngredientGroup {
    pub group_name: String,
    pub products_count: i64,
    pub units_sold: i64,
    pub total_cost: rust_decimal::Decimal,
    pub total_revenue: rust_decimal::Decimal,
    pub total_margin: rust_decimal::Decimal,
}

/// CSV row for report export
#[derive(Debug, Clone)]
pub struct CsvRow {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl CsvRow {
    /// Create a new CSV row structure
    pub fn new(headers: Vec<String>) -> Self {
        Self { headers, rows: Vec::new() }
    }

    /// Add a data row
    pub fn add_row(&mut self, row: Vec<String>) {
        self.rows.push(row);
    }

    /// Convert to CSV string
    pub fn to_csv(&self) -> String {
        let mut output = String::new();
        
        // Escape and join headers
        output.push_str(&self.format_row(&self.headers));
        
        // Format each data row
        for row in &self.rows {
            output.push_str(&self.format_row(row));
        }
        
        output
    }

    /// Format a single CSV row with proper escaping
    fn format_row(&self, row: &[String]) -> String {
        row.iter()
            .map(|cell| self.escape_csv_cell(cell))
            .collect::<Vec<_>>()
            .join(",")
            + "\n"
    }

    /// Escape a CSV cell (quote if contains comma, quote, or newline)
    fn escape_csv_cell(&self, cell: &str) -> String {
        if cell.contains(',') || cell.contains('"') || cell.contains('\n') {
            format!("\"{}\"", cell.replace('"', "\"\""))
        } else {
            cell.to_string()
        }
    }
}

/// Totals for the full report period
#[derive(Debug, Clone, Serialize)]
pub struct ReportTotals {
    pub total_cost: rust_decimal::Decimal,
    pub total_revenue: rust_decimal::Decimal,
    pub total_margin: rust_decimal::Decimal,
    pub order_count: i64,
    pub item_count: i64,
}

impl ReportTotals {
    /// Create default totals (all zeros)
    pub fn zero() -> Self {
        Self {
            total_cost: rust_decimal::Decimal::ZERO,
            total_revenue: rust_decimal::Decimal::ZERO,
            total_margin: rust_decimal::Decimal::ZERO,
            order_count: 0,
            item_count: 0,
        }
    }

    /// Calculate averages from totals
    pub fn average_margin(&self) -> Option<rust_decimal::Decimal> {
        if self.order_count > 0 {
            Some(self.total_margin / rust_decimal::Decimal::from(self.order_count))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_csv_escaping() {
        let mut csv = CsvRow::new(vec![
            "Name".to_string(),
            "Description".to_string(),
            "Price".to_string(),
        ]);

        // Normal row
        csv.add_row(vec![
            "Burger".to_string(),
            "Cheese Burger".to_string(),
            "8.99".to_string(),
        ]);

        // Row with comma
        csv.add_row(vec![
            "Hot Dog".to_string(),
            "With mustard, ketchup".to_string(),
            "5.99".to_string(),
        ]);

        let output = csv.to_csv();
        assert!(output.contains("\"With mustard, ketchup\""));
    }

    #[test]
    fn test_report_totals() {
        let totals = ReportTotals {
            total_cost: rust_decimal::Decimal::from_str("10.00").unwrap(),
            total_revenue: rust_decimal::Decimal::from_str("15.00").unwrap(),
            total_margin: rust_decimal::Decimal::from_str("5.00").unwrap(),
            order_count: 10,
            item_count: 25,
        };

        assert_eq!(totals.average_margin(), Some(rust_decimal::Decimal::from_str("0.50").unwrap()));
    }
}
