//! PostgreSQL access layer.
//!
//! Every query in this module is parameterized; no SQL string is ever built
//! from user input. The repository exposes synchronous methods that bridge to
//! the shared tokio runtime via `crate::runtime::block_on`, which is safe
//! because HTTP worker threads (tiny_http) run outside the runtime.

use std::sync::Arc;

use deadpool_postgres::{Config as PoolConfig, ManagerConfig, Pool, RecyclingMethod, Runtime};
use rust_decimal::Decimal;
use tracing::debug;

use crate::error::{AppError, AppResult};
use crate::model::*;
use crate::runtime;

/// Synchronous wrapper around an async PostgreSQL repository.
#[derive(Clone)]
pub struct PostgresRepository {
    pool: Arc<Pool>,
}

impl PostgresRepository {
    /// Builds the pool from a `postgres://` URL.
    pub fn new(database_url: &str) -> AppResult<Self> {
        let mut config = PoolConfig::new();
        config.url = Some(database_url.to_string());
        config.manager = Some(ManagerConfig {
            recycling_method: RecyclingMethod::Fast,
        });
        let pool = config
            .create_pool(Some(Runtime::Tokio1), tokio_postgres::NoTls)
            .map_err(|e| AppError::Internal(format!("cannot build database pool: {}", e)))?;
        Ok(Self { pool: Arc::new(pool) })
    }

    /// Verifies database connectivity (used by `/health`).
    pub fn health_check(&self) -> AppResult<()> {
        runtime::block_on(async {
            let client = self.client().await?;
            client
                .simple_query("SELECT 1")
                .await
                .map_err(AppError::from)?;
            Ok(())
        })
    }

    async fn client(&self) -> AppResult<deadpool_postgres::Client> {
        self.pool
            .get()
            .await
            .map_err(|e| AppError::Internal(format!("database pool exhausted: {}", e)))
    }

    // ---------------------------------------------------------------- menu

    /// Returns categories and products for the public menu, ordered for display.
    pub fn menu(&self) -> AppResult<Vec<CategoryWithProducts>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let categories = client
                .query(
                    "SELECT id, name, description, display_order FROM categories ORDER BY display_order, name",
                    &[],
                )
                .await?;
            let products = client
                .query(
                    "SELECT p.id, p.category_id, c.name AS category_name, p.name, p.description,
                            p.unit_cost, p.sale_price, p.available, p.display_order
                     FROM products p JOIN categories c ON c.id = p.category_id
                     ORDER BY p.display_order, p.name",
                    &[],
                )
                .await?;

            let mut result: Vec<CategoryWithProducts> = Vec::new();
            for row in categories {
                result.push(CategoryWithProducts {
                    category: Category {
                        id: row.get("id"),
                        name: row.get("name"),
                        description: row.get("description"),
                        display_order: row.get("display_order"),
                    },
                    products: Vec::new(),
                });
            }
            for row in products {
                let category_id: i32 = row.get("category_id");
                if let Some(group) = result
                    .iter_mut()
                    .find(|group| group.category.id == category_id)
                {
                    group.products.push(Product {
                        id: row.get("id"),
                        category_id,
                        category_name: row.get("category_name"),
                        name: row.get("name"),
                        description: row.get("description"),
                        unit_cost: decimal_from_row(&row, "unit_cost"),
                        sale_price: decimal_from_row(&row, "sale_price"),
                        available: row.get("available"),
                        display_order: row.get("display_order"),
                    });
                }
            }
            Ok(result)
        })
    }

    /// Returns the featured (popular) products for the home page: the first
    /// `limit` available products by display order, each tagged with its
    /// category name.
    pub fn featured_products(&self, limit: i64) -> AppResult<Vec<Product>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let rows = client
                .query(
                    "SELECT p.id, p.category_id, c.name AS category_name, p.name, p.description,
                            p.unit_cost, p.sale_price, p.available, p.display_order
                     FROM products p JOIN categories c ON c.id = p.category_id
                     WHERE p.available
                     ORDER BY p.display_order, p.name
                     LIMIT $1",
                    &[&limit],
                )
                .await?;
            Ok(rows
                .iter()
                .map(|row| Product {
                    id: row.get("id"),
                    category_id: row.get("category_id"),
                    category_name: row.get("category_name"),
                    name: row.get("name"),
                    description: row.get("description"),
                    unit_cost: decimal_from_row(row, "unit_cost"),
                    sale_price: decimal_from_row(row, "sale_price"),
                    available: row.get("available"),
                    display_order: row.get("display_order"),
                })
                .collect())
        })
    }

    // ---------------------------------------------------------------- orders

    /// Inserts a new order and its items inside one transaction.
    /// Product prices/costs are read from the database at order time;
    /// availability was already validated by the order service.
    pub fn create_order(
        &self,
        order_number: &str,
        customer_name: &str,
        customer_phone: &str,
        pickup_time: &str,
        notes: &str,
        lines: &[(i32, i32)], // (product_id, quantity)
    ) -> AppResult<String> {
        runtime::block_on(async {
            let mut client = self.client().await?;
            let transaction = client.transaction().await?;

            let pickup: chrono::DateTime<chrono::offset::Utc> = parse_timestamp(pickup_time)
                .ok_or_else(|| {
                    AppError::Validation(vec![field_error(
                        "pickup_time",
                        "invalid pickup time",
                    )])
                })?;

            let order_row = transaction
                .query_one(
                    "INSERT INTO orders (order_number, customer_name, customer_phone, pickup_time, notes)
                     VALUES ($1, $2, $3, $4, $5)
                     RETURNING id",
                    &[&order_number, &customer_name, &customer_phone, &pickup, &notes],
                )
                .await?;
            let order_id: i32 = order_row.get(0);

            for (product_id, quantity) in lines {
                let product = transaction
                    .query_opt(
                        "SELECT name, unit_cost, sale_price FROM products WHERE id = $1",
                        &[product_id],
                    )
                    .await?;
                let Some(product) = product else {
                    return Err(AppError::Validation(vec![field_error(
                        "items",
                        format!("product {} does not exist", product_id).as_str(),
                    )]));
                };
                transaction
                    .execute(
                        "INSERT INTO order_items (order_id, product_id, product_name, quantity, unit_cost, unit_price)
                         VALUES ($1, $2, $3, $4, $5, $6)",
                        &[
                            &order_id,
                            &product_id,
                            &product.get::<_, String>("name"),
                            quantity,
                            &product.get::<_, Decimal>("unit_cost"),
                            &product.get::<_, Decimal>("sale_price"),
                        ],
                    )
                    .await?;
            }

            transaction.commit().await?;
            debug!(order_number, "order created");
            Ok(order_number.to_string())
        })
    }

    /// Returns the confirmed order for the public confirmation page.
    pub fn order_by_number(&self, order_number: &str) -> AppResult<Option<ConfirmedOrder>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let Some(order_row) = client
                .query_opt(
                    "SELECT order_number, customer_name, customer_phone, pickup_time, notes
                     FROM orders WHERE order_number = $1",
                    &[&order_number],
                )
                .await?
            else {
                return Ok(None);
            };

            let item_rows = client
                .query(
                    "SELECT product_name, quantity, unit_price
                     FROM order_items WHERE order_id = (SELECT id FROM orders WHERE order_number = $1)
                     ORDER BY id",
                    &[&order_number],
                )
                .await?;

            let mut total = Decimal::ZERO;
            let items = item_rows
                .iter()
                .map(|row| {
                    let unit_price: Decimal = row.get("unit_price");
                    let quantity: i32 = row.get("quantity");
                    let line_total = unit_price * Decimal::from(quantity);
                    total += line_total;
                    ConfirmedOrderItem {
                        product_name: row.get("product_name"),
                        quantity,
                        unit_price,
                        line_total,
                    }
                })
                .collect();

            Ok(Some(ConfirmedOrder {
                order_number: order_row.get("order_number"),
                customer_name: order_row.get("customer_name"),
                customer_phone: order_row.get("customer_phone"),
                pickup_time: format_chrono(order_row.get::<_, chrono::DateTime<chrono::offset::Utc>>("pickup_time")),
                notes: order_row.get("notes"),
                total,
                items,
            }))
        })
    }

    /// Lists orders for the administration area, newest first.
    pub fn list_orders(&self) -> AppResult<Vec<AdminOrder>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let rows = client
                .query(
                    "SELECT o.id, o.order_number, o.customer_name, o.customer_phone,
                            o.pickup_time, o.created_at, o.status,
                            COALESCE(SUM(oi.quantity), 0) AS item_count,
                            COALESCE(SUM(oi.quantity * oi.unit_price), 0) AS total
                     FROM orders o
                     LEFT JOIN order_items oi ON oi.order_id = o.id
                     GROUP BY o.id
                     ORDER BY o.created_at DESC, o.id DESC
                     LIMIT 500",
                    &[],
                )
                .await?;
            Ok(rows
                .iter()
                .map(|row| AdminOrder {
                    id: row.get("id"),
                    order_number: row.get("order_number"),
                    customer_name: row.get("customer_name"),
                    customer_phone: row.get("customer_phone"),
                    pickup_time: format_chrono(row.get("pickup_time")),
                    created_at: format_chrono(row.get("created_at")),
                    status: row.get("status"),
                    item_count: row.get("item_count"),
                    total: decimal_from_row(row, "total"),
                })
                .collect())
        })
    }

    /// Changes the status of an order.
    pub fn set_order_status(&self, order_id: i32, status: &str) -> AppResult<bool> {
        if !ORDER_STATUSES.contains(&status) {
            return Err(AppError::BadRequest(format!("unknown status '{}'", status)));
        }
        runtime::block_on(async {
            let client = self.client().await?;
            let updated = client
                .execute("UPDATE orders SET status = $1 WHERE id = $2", &[&status, &order_id])
                .await?;
            Ok(updated > 0)
        })
    }

    // ---------------------------------------------------------------- reports

    /// Cost report for the inclusive date range `[from, to]`.
    pub fn cost_report(&self, from: &str, to: &str) -> AppResult<CostReport> {
        let from_date = parse_date(from)
            .ok_or_else(|| AppError::Validation(vec![field_error("from", "invalid date, use YYYY-MM-DD")]))?;
        let to_date = parse_date(to)
            .ok_or_else(|| AppError::Validation(vec![field_error("to", "invalid date, use YYYY-MM-DD")]))?;
        if from_date > to_date {
            return Err(AppError::Validation(vec![field_error(
                "from",
                "'from' date must be on or before 'to' date",
            )]));
        }

        runtime::block_on(async {
            let client = self.client().await?;
            let from_ts: chrono::DateTime<chrono::offset::Utc> = from_date
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| AppError::Internal("date arithmetic failed".into()))?
                .and_utc();
            let to_ts_exclusive: chrono::DateTime<chrono::offset::Utc> = (to_date
                + chrono::Duration::days(1))
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| AppError::Internal("date arithmetic failed".into()))?
                .and_utc();

            // Only non-cancelled orders contribute to cost/revenue.
            let totals = self
                .report_totals(&client, from_ts, to_ts_exclusive)
                .await?;
            let by_day = self
                .report_by_day(&client, from_ts, to_ts_exclusive)
                .await?;
            let by_product = self
                .report_by_product(&client, from_ts, to_ts_exclusive)
                .await?;
            let by_category = self
                .report_by_category(&client, from_ts, to_ts_exclusive)
                .await?;

            Ok(CostReport {
                from: from.to_string(),
                to: to.to_string(),
                totals,
                by_day,
                by_product,
                by_category,
            })
        })
    }

    async fn report_totals(
        &self,
        client: &deadpool_postgres::Client,
        from: chrono::DateTime<chrono::offset::Utc>,
        to: chrono::DateTime<chrono::offset::Utc>,
    ) -> AppResult<MoneyTotals> {
        let row = client
            .query_one(
                "SELECT COALESCE(SUM(oi.quantity * oi.unit_cost), 0) AS cost,
                        COALESCE(SUM(oi.quantity * oi.unit_price), 0) AS revenue
                 FROM order_items oi JOIN orders o ON o.id = oi.order_id
                 WHERE o.created_at >= $1 AND o.created_at < $2 AND o.status <> 'cancelled'",
                &[&from, &to],
            )
            .await?;
        Ok(MoneyTotals {
            cost: decimal_from_row(&row, "cost"),
            revenue: decimal_from_row(&row, "revenue"),
        })
    }

    async fn report_by_day(
        &self,
        client: &deadpool_postgres::Client,
        from: chrono::DateTime<chrono::offset::Utc>,
        to: chrono::DateTime<chrono::offset::Utc>,
    ) -> AppResult<Vec<ReportRow>> {
        let rows = client
            .query(
                "SELECT to_char(date_trunc('day', o.created_at), 'YYYY-MM-DD') AS label,
                        COALESCE(SUM(oi.quantity), 0) AS quantity,
                        COALESCE(SUM(oi.quantity * oi.unit_cost), 0) AS cost,
                        COALESCE(SUM(oi.quantity * oi.unit_price), 0) AS revenue
                 FROM order_items oi JOIN orders o ON o.id = oi.order_id
                 WHERE o.created_at >= $1 AND o.created_at < $2 AND o.status <> 'cancelled'
                 GROUP BY 1 ORDER BY 1",
                &[&from, &to],
            )
            .await?;
        Ok(rows.iter().map(report_row_from_row).collect())
    }

    async fn report_by_product(
        &self,
        client: &deadpool_postgres::Client,
        from: chrono::DateTime<chrono::offset::Utc>,
        to: chrono::DateTime<chrono::offset::Utc>,
    ) -> AppResult<Vec<ReportRow>> {
        let rows = client
            .query(
                "SELECT oi.product_name AS label,
                        COALESCE(SUM(oi.quantity), 0) AS quantity,
                        COALESCE(SUM(oi.quantity * oi.unit_cost), 0) AS cost,
                        COALESCE(SUM(oi.quantity * oi.unit_price), 0) AS revenue
                 FROM order_items oi JOIN orders o ON o.id = oi.order_id
                 WHERE o.created_at >= $1 AND o.created_at < $2 AND o.status <> 'cancelled'
                 GROUP BY 1 ORDER BY SUM(oi.quantity * oi.unit_price) DESC, 1",
                &[&from, &to],
            )
            .await?;
        Ok(rows.iter().map(report_row_from_row).collect())
    }

    async fn report_by_category(
        &self,
        client: &deadpool_postgres::Client,
        from: chrono::DateTime<chrono::offset::Utc>,
        to: chrono::DateTime<chrono::offset::Utc>,
    ) -> AppResult<Vec<ReportRow>> {
        let rows = client
            .query(
                "SELECT c.name AS label,
                        COALESCE(SUM(oi.quantity), 0) AS quantity,
                        COALESCE(SUM(oi.quantity * oi.unit_cost), 0) AS cost,
                        COALESCE(SUM(oi.quantity * oi.unit_price), 0) AS revenue
                 FROM order_items oi
                 JOIN orders o ON o.id = oi.order_id
                 JOIN products p ON p.id = oi.product_id
                 JOIN categories c ON c.id = p.category_id
                 WHERE o.created_at >= $1 AND o.created_at < $2 AND o.status <> 'cancelled'
                 GROUP BY c.name ORDER BY c.name",
                &[&from, &to],
            )
            .await?;
        Ok(rows.iter().map(report_row_from_row).collect())
    }

    /// Aggregated KPIs for the dashboard.
    pub fn dashboard_stats(&self) -> AppResult<DashboardStats> {
        runtime::block_on(async {
            let client = self.client().await?;
            let midnight = chrono::Utc::now().date_naive().and_hms_opt(0, 0, 0).ok_or_else(|| {
                AppError::Internal("date arithmetic failed".into())
            })?;
            let today_start = midnight.and_utc();

            let row = client
                .query_one(
                    "SELECT
                        (SELECT COUNT(*) FROM orders
                          WHERE created_at >= $1 AND status <> 'cancelled') AS orders_today,
                        (SELECT COUNT(*) FROM orders
                          WHERE status IN ('received', 'preparing', 'ready')) AS open_orders",
                    &[&today_start],
                )
                .await?;
            let money = self.report_totals(&client, today_start, today_start + chrono::Duration::days(1)).await?;

            Ok(DashboardStats {
                orders_today: row.get("orders_today"),
                open_orders: row.get("open_orders"),
                revenue_today: money.revenue,
                cost_today: money.cost,
            })
        })
    }

    // ---------------------------------------------------------------- auth

    /// Looks up a staff user by username (returns the stored hash).
    pub fn find_staff_user(&self, username: &str) -> AppResult<Option<StaffUser>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let row = client
                .query_opt(
                    "SELECT id, username, password_hash FROM staff_users WHERE username = $1",
                    &[&username],
                )
                .await?;
            Ok(row.map(|row| StaffUser {
                id: row.get("id"),
                username: row.get("username"),
            }))
        })
    }

    /// Returns the stored password hash for a staff user.
    pub fn staff_password_hash(&self, username: &str) -> AppResult<Option<String>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let row = client
                .query_opt(
                    "SELECT password_hash FROM staff_users WHERE username = $1",
                    &[&username],
                )
                .await?;
            Ok(row.map(|row| row.get("password_hash")))
        })
    }
}

// ---------------------------------------------------------------------- helpers

fn decimal_from_row(row: &tokio_postgres::Row, column: &str) -> Decimal {
    row.try_get::<_, Decimal>(column).unwrap_or_default()
}

fn report_row_from_row(row: &tokio_postgres::Row) -> ReportRow {
    ReportRow {
        label: row.get("label"),
        quantity: row.get("quantity"),
        cost: decimal_from_row(row, "cost"),
        revenue: decimal_from_row(row, "revenue"),
    }
}

fn field_error(field: &str, message: &str) -> crate::error::ValidationError {
    crate::error::ValidationError {
        field: field.to_string(),
        message: message.to_string(),
    }
}

/// Parses the accepted timestamp formats: `YYYY-MM-DDTHH:MM` (local naive) or
/// full RFC 3339. Returns UTC.
pub fn parse_timestamp(value: &str) -> Option<chrono::DateTime<chrono::offset::Utc>> {
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(value) {
        return Some(parsed.with_timezone(&chrono::Utc));
    }
    chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .ok()
        .map(|naive| naive.and_utc())
}

/// Parses a `YYYY-MM-DD` date.
pub fn parse_date(value: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

/// Renders a timestamp as `YYYY-MM-DD HH:MM` for display.
fn format_chrono(value: chrono::DateTime<chrono::offset::Utc>) -> String {
    value.format("%Y-%m-%d %H:%M").to_string()
}