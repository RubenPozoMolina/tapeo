//! CSV report generation
//! 
//! Export reports as CSV files.

use std::fmt::Write;
use rust_decimal::Decimal;

/// Escape a value for CSV
fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Format decimal for CSV
fn format_decimal(value: Decimal) -> String {
    format!("{:.2}", value)
}

/// Generate CSV header row
pub fn report_summary_header() -> String {
    "Period Start,Period End,Total Revenue,Total Cost,Total Margin,Margin %,Order Count".to_string()
}

/// Generate CSV row for report summary
pub fn report_summary_row(start: &str, end: &str, revenue: Decimal, cost: Decimal, margin: Decimal, margin_pct: Decimal, order_count: i64) -> String {
    format!(
        "{},{},{},{},{},{},{}",
        csv_escape(start),
        csv_escape(end),
        format_decimal(revenue),
        format_decimal(cost),
        format_decimal(margin),
        format_decimal(margin_pct),
        order_count
    )
}

/// Generate CSV header row for daily breakdown
pub fn daily_breakdown_header() -> String {
    "Date,Revenue,Cost,Margin,Order Count".to_string()
}

/// Generate CSV row for daily breakdown
pub fn daily_breakdown_row(date: &str, revenue: Decimal, cost: Decimal, margin: Decimal, order_count: i64) -> String {
    format!(
        "{},{},{},{},{}",
        csv_escape(date),
        format_decimal(revenue),
        format_decimal(cost),
        format_decimal(margin),
        order_count
    )
}

/// Generate CSV header row for product breakdown
pub fn product_breakdown_header() -> String {
    "Product,Category,Quantity Sold,Revenue,Cost,Margin,Margin %".to_string()
}

/// Generate CSV row for product breakdown
pub fn product_breakdown_row(name: &str, category: &str, quantity: i64, revenue: Decimal, cost: Decimal, margin: Decimal, margin_pct: Decimal) -> String {
    format!(
        "{},{},{},{},{},{},{}",
        csv_escape(name),
        csv_escape(category),
        quantity,
        format_decimal(revenue),
        format_decimal(cost),
        format_decimal(margin),
        format_decimal(margin_pct)
    )
}

/// Generate CSV header row for category breakdown
pub fn category_breakdown_header() -> String {
    "Category,Revenue,Cost,Margin,Margin %,Order Count".to_string()
}

/// Generate CSV row for category breakdown
pub fn category_breakdown_row(name: &str, revenue: Decimal, cost: Decimal, margin: Decimal, margin_pct: Decimal, order_count: i64) -> String {
    format!(
        "{},{},{},{},{},{}",
        csv_escape(name),
        format_decimal(revenue),
        format_decimal(cost),
        format_decimal(margin),
        format_decimal(margin_pct),
        order_count
    )
}

/// Generate full report CSV
pub fn full_report_csv(
    start: &str,
    end: &str,
    summary_revenue: Decimal,
    summary_cost: Decimal,
    summary_margin: Decimal,
    summary_margin_pct: Decimal,
    order_count: i64,
    by_day: &[(&str, Decimal, Decimal, Decimal, i64)],
    by_product: &[(&str, &str, i64, Decimal, Decimal, Decimal, Decimal)],
    by_category: &[(&str, Decimal, Decimal, Decimal, Decimal, i64)],
) -> String {
    let mut csv = String::new();

    // Summary section
    csv.push_str(&report_summary_header());
    csv.push('\n');
    csv.push_str(&report_summary_row(
        start, end, summary_revenue, summary_cost, summary_margin, summary_margin_pct, order_count
    ));
    csv.push_str("\n\n");

    // Daily breakdown
    csv.push_str(&daily_breakdown_header());
    csv.push('\n');
    for row in by_day {
        csv.push_str(&daily_breakdown_row(row.0, row.1, row.2, row.3, row.4));
        csv.push('\n');
    }
    csv.push_str("\n");

    // Product breakdown
    csv.push_str(&product_breakdown_header());
    csv.push('\n');
    for row in by_product {
        csv.push_str(&product_breakdown_row(row.0, row.1, row.2, row.3, row.4, row.5, row.6));
        csv.push('\n');
    }
    csv.push_str("\n");

    // Category breakdown
    csv.push_str(&category_breakdown_header());
    csv.push('\n');
    for row in by_category {
        csv.push_str(&category_breakdown_row(row.0, row.1, row.2, row.3, row.4, row.5));
        csv.push('\n');
    }

    csv
}
