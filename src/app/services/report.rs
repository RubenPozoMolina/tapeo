//! Report service
//! 
//! Handles financial report generation with aggregations.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use deadpool_postgres::Pool;
use crate::app::models::{ReportSummary, ReportDay, ReportProduct, ReportCategory, FullReport};
use crate::app::error::AppError;
use tracing::{info, Instrument};

/// Service for report generation
pub struct ReportService {
    pool: Pool,
}

impl ReportService {
    /// Create a new report service
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    /// Generate a comprehensive report for a date range
    pub async fn generate_report(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<FullReport, AppError> {
        info!(?from, ?to, "Generating report");

        let pool = self.pool.clone();
        let runtime = tokio::runtime::Handle::current();
        
        // Execute all queries in parallel
        let (summary, by_day, by_product, by_category) = runtime.block_on(async {
            let pool = pool.clone();
            let from_copy = from;
            let to_copy = to;
            
            let summary_fut = get_summary(pool.clone(), from_copy.clone(), to_copy.clone());
            let by_day_fut = get_by_day(pool.clone(), from_copy.clone(), to_copy.clone());
            let by_product_fut = get_by_product(pool.clone(), from_copy.clone(), to_copy.clone());
            let by_category_fut = get_by_category(pool, from_copy, to_copy);

            tokio::join!(summary_fut, by_day_fut, by_product_fut, by_category_fut)
        });

        Ok(FullReport {
            summary: summary?,
            by_day: by_day?,
            by_product: by_product?,
            by_category: by_category?,
        })
    }
}

/// Get report summary for date range
async fn get_summary(pool: Pool, from: NaiveDate, to: NaiveDate) -> Result<ReportSummary, AppError> {
    let client = pool.get().await
        .map_err(|e| AppError::Database(e.to_string()))?;

    let query_span = tracing::info_span!("db_report_summary");
    
    let row = client
        .query_one(
            "
            SELECT 
                COALESCE(SUM(total_revenue), 0) as total_revenue,
                COALESCE(SUM(total_cost), 0) as total_cost,
                COUNT(*) as order_count
            FROM orders
            WHERE DATE(created_at::date) >= $1 
              AND DATE(created_at::date) <= $2
            ",
            &[&from, &to],
        )
        .instrument(query_span)
        .await
        .map_err(|e| {
            tracing::error!("Failed to generate summary: {}", e);
            AppError::Database(e.to_string())
        })?;

    let total_revenue: Decimal = row.get("total_revenue");
    let total_cost: Decimal = row.get("total_cost");
    let order_count: i64 = row.get("order_count");
    let margin = total_revenue - total_cost;
    
    let margin_percentage = if total_revenue > Decimal::ZERO {
        (margin / total_revenue) * Decimal::from(100)
    } else {
        Decimal::ZERO
    };

    Ok(ReportSummary {
        from_date: from,
        to_date: to,
        total_revenue,
        total_cost,
        total_margin: margin,
        margin_percentage,
        order_count,
    })
}

/// Get daily breakdown for date range
async fn get_by_day(pool: Pool, from: NaiveDate, to: NaiveDate) -> Result<Vec<ReportDay>, AppError> {
    let client = pool.get().await
        .map_err(|e| AppError::Database(e.to_string()))?;

    let query_span = tracing::info_span!("db_report_by_day");
    
    let rows = client
        .query(
            "
            SELECT 
                DATE(created_at::date) as date,
                COALESCE(SUM(total_revenue), 0) as revenue,
                COALESCE(SUM(total_cost), 0) as cost,
                COUNT(*) as order_count
            FROM orders
            WHERE DATE(created_at::date) >= $1 
              AND DATE(created_at::date) <= $2
            GROUP BY DATE(created_at::date)
            ORDER BY date
            ",
            &[&from, &to],
        )
        .instrument(query_span)
        .await
        .map_err(|e| {
            tracing::error!("Failed to generate daily breakdown: {}", e);
            AppError::Database(e.to_string())
        })?;

    let days = rows
        .into_iter()
        .map(|row| {
            let date: NaiveDate = row.get("date");
            let revenue: Decimal = row.get("revenue");
            let cost: Decimal = row.get("cost");
            let margin = revenue - cost;
            let order_count: i64 = row.get("order_count");

            ReportDay {
                date,
                revenue,
                cost,
                margin,
                order_count,
            }
        })
        .collect();

    Ok(days)
}

/// Get product breakdown for date range
async fn get_by_product(pool: Pool, from: NaiveDate, to: NaiveDate) -> Result<Vec<ReportProduct>, AppError> {
    let client = pool.get().await
        .map_err(|e| AppError::Database(e.to_string()))?;

    let query_span = tracing::info_span!("db_report_by_product");
    
    let rows = client
        .query(
            "
            SELECT 
                p.id as product_id,
                p.name as product_name,
                c.name as category_name,
                SUM(oi.quantity) as quantity_sold,
                SUM(oi.quantity * oi.unit_price) as revenue,
                SUM(oi.quantity * oi.unit_cost) as cost
            FROM order_items oi
            JOIN products p ON oi.product_id = p.id
            JOIN categories c ON p.category_id = c.id
            JOIN orders o ON oi.order_id = o.id
            WHERE DATE(o.created_at::date) >= $1 
              AND DATE(o.created_at::date) <= $2
              AND o.status != 'cancelled'
            GROUP BY p.id, p.name, c.name
            ORDER BY revenue DESC
            ",
            &[&from, &to],
        )
        .instrument(query_span)
        .await
        .map_err(|e| {
            tracing::error!("Failed to generate product breakdown: {}", e);
            AppError::Database(e.to_string())
        })?;

    let products = rows
        .into_iter()
        .map(|row| {
            let product_id: uuid::Uuid = row.get("product_id");
            let revenue: Decimal = row.get("revenue");
            let cost: Decimal = row.get("cost");
            let margin = revenue - cost;
            let margin_percentage = if revenue > Decimal::ZERO {
                (margin / revenue) * Decimal::from(100)
            } else {
                Decimal::ZERO
            };

            ReportProduct {
                product_id,
                product_name: row.get("product_name"),
                category_name: row.get("category_name"),
                quantity_sold: row.get("quantity_sold"),
                revenue,
                cost,
                margin,
                margin_percentage,
            }
        })
        .collect();

    Ok(products)
}

/// Get category breakdown for date range
async fn get_by_category(pool: Pool, from: NaiveDate, to: NaiveDate) -> Result<Vec<ReportCategory>, AppError> {
    let client = pool.get().await
        .map_err(|e| AppError::Database(e.to_string()))?;

    let query_span = tracing::info_span!("db_report_by_category");
    
    let rows = client
        .query(
            "
            SELECT 
                c.id as category_id,
                c.name as category_name,
                COALESCE(SUM(oi.quantity * oi.unit_price), 0) as revenue,
                COALESCE(SUM(oi.quantity * oi.unit_cost), 0) as cost,
                COUNT(DISTINCT o.id) as order_count
            FROM order_items oi
            JOIN products p ON oi.product_id = p.id
            JOIN categories c ON p.category_id = c.id
            JOIN orders o ON oi.order_id = o.id
            WHERE DATE(o.created_at::date) >= $1 
              AND DATE(o.created_at::date) <= $2
              AND o.status != 'cancelled'
            GROUP BY c.id, c.name
            ORDER BY revenue DESC
            ",
            &[&from, &to],
        )
        .instrument(query_span)
        .await
        .map_err(|e| {
            tracing::error!("Failed to generate category breakdown: {}", e);
            AppError::Database(e.to_string())
        })?;

    let categories = rows
        .into_iter()
        .map(|row| {
            let category_id: uuid::Uuid = row.get("category_id");
            let revenue: Decimal = row.get("revenue");
            let cost: Decimal = row.get("cost");
            let margin = revenue - cost;
            let margin_percentage = if revenue > Decimal::ZERO {
                (margin / revenue) * Decimal::from(100)
            } else {
                Decimal::ZERO
            };
            let order_count: i64 = row.get("order_count");

            ReportCategory {
                category_id,
                category_name: row.get("category_name"),
                revenue,
                cost,
                margin,
                margin_percentage,
                order_count,
            }
        })
        .collect();

    Ok(categories)
}
