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
    ///
    /// Archived products and hidden categories never appear here.
    pub fn menu(&self) -> AppResult<Vec<CategoryWithProducts>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let categories = client
                .query(
                    "SELECT id, name, description, display_order FROM categories
                     WHERE NOT hidden ORDER BY display_order, name",
                    &[],
                )
                .await?;
            let products = client
                .query(
                    "SELECT p.id, p.category_id, c.name AS category_name, p.name, p.description,
                            p.unit_cost, p.sale_price, p.available, p.display_order
                     FROM products p JOIN categories c ON c.id = p.category_id
                     WHERE p.archived_at IS NULL AND NOT c.hidden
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
                        hidden: false,
                        product_count: 0,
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
                    group.products.push(product_from_row(&row));
                }
            }
            Ok(result)
        })
    }

    /// Returns the featured (popular) products for the home page: the first
    /// `limit` available products by display order, each tagged with its
    /// category name. Archived products never appear here.
    pub fn featured_products(&self, limit: i64) -> AppResult<Vec<Product>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let rows = client
                .query(
                    "SELECT p.id, p.category_id, c.name AS category_name, p.name, p.description,
                            p.unit_cost, p.sale_price, p.available, p.display_order
                     FROM products p JOIN categories c ON c.id = p.category_id
                     WHERE p.available AND p.archived_at IS NULL AND NOT c.hidden
                     ORDER BY p.display_order, p.name
                     LIMIT $1",
                    &[&limit],
                )
                .await?;
            Ok(rows.iter().map(product_from_row).collect())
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

    // ------------------------------------------------- product management (private)

    /// Lists products for the management screen, with search, filters,
    /// sorting and pagination. Archived products only appear when the
    /// availability filter is exactly `archived`.
    ///
    /// The ordering expression is built from a fixed whitelist in
    /// [`product_order_expression`]; no user text ever reaches SQL.
    pub fn list_products(&self, query: &crate::model::ProductListQuery) -> AppResult<Vec<Product>> {
        let order_expression = product_order_expression(&query.sort, &query.direction);
        let per_page: i64 = 20;
        let page = query.page.max(1);
        let offset = (page - 1) * per_page;

        // The availability filter selects one of three fixed WHERE clauses;
        // the remaining values are parameterized.
        let availability_clause: &str = match query.availability.as_str() {
            "available" => "p.available AND p.archived_at IS NULL",
            "unavailable" => "NOT p.available AND p.archived_at IS NULL",
            "archived" => "p.archived_at IS NOT NULL",
            _ => "p.archived_at IS NULL",
        };

        runtime::block_on(async {
            let client = self.client().await?;
            let rows = client
                .query(
                    &format!(
                        "SELECT p.id, p.category_id, c.name AS category_name, p.name, p.description,
                                p.unit_cost, p.sale_price, p.available, p.display_order,
                                (p.archived_at IS NOT NULL) AS archived
                         FROM products p JOIN categories c ON c.id = p.category_id
                         WHERE {availability_clause}
                           AND ($1 = '' OR LOWER(p.name) LIKE '%' || LOWER($1) || '%')
                           AND ($2 = 0 OR p.category_id = $2)
                         ORDER BY {order_expression}
                         LIMIT {per_page} OFFSET {offset}",
                    ),
                    &[
                        &query.search,
                        &(query.category_id.trim().parse::<i32>().unwrap_or(0)),
                    ],
                )
                .await?;
            Ok(rows.iter().map(product_from_row).collect())
        })
    }

    /// Names of every non-archived product except `exclude_id`, lower-cased.
    /// Used to enforce the unique-name rule without racing the UI.
    pub fn active_product_names(&self, exclude_id: Option<i32>) -> AppResult<std::collections::HashSet<String>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let rows = client
                .query(
                    "SELECT name FROM products WHERE archived_at IS NULL AND ($1::int IS NULL OR id <> $1)",
                    &[&exclude_id],
                )
                .await?;
            Ok(rows
                .iter()
                .map(|row| row.get::<_, String>("name"))
                .map(|name| name.to_lowercase())
                .collect())
        })
    }

    /// Returns one product by id, or `None`.
    pub fn get_product(&self, product_id: i32) -> AppResult<Option<Product>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let row = client
                .query_opt(
                    "SELECT p.id, p.category_id, c.name AS category_name, p.name, p.description,
                            p.unit_cost, p.sale_price, p.available, p.display_order,
                            (p.archived_at IS NOT NULL) AS archived
                     FROM products p JOIN categories c ON c.id = p.category_id
                     WHERE p.id = $1",
                    &[&product_id],
                )
                .await?;
            Ok(row.as_ref().map(product_from_row))
        })
    }

    /// Inserts a new product; returns its id.
    pub fn create_product(&self, form: &crate::model::ProductForm) -> AppResult<i32> {
        let category_id = form.category_id.trim().parse::<i32>().unwrap_or(0);
        let unit_cost = crate::validation::parse_money(&form.unit_cost).unwrap_or_default();
        let sale_price = crate::validation::parse_money(&form.sale_price).unwrap_or_default();
        let display_order = form.display_order.trim().parse::<i32>().unwrap_or(0);

        runtime::block_on(async {
            let client = self.client().await?;
            let row = client
                .query_one(
                    "INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order)
                     VALUES ($1, $2, $3, $4, $5, $6, $7)
                     RETURNING id",
                    &[
                        &category_id,
                        &form.name.trim(),
                        &form.description.trim(),
                        &unit_cost,
                        &sale_price,
                        &form.available,
                        &display_order,
                    ],
                )
                .await?;
            Ok(row.get(0))
        })
    }

    /// Updates an existing product. Availability and display order change too,
    /// so the quick toggle shares this statement.
    pub fn update_product(&self, product_id: i32, form: &crate::model::ProductForm) -> AppResult<bool> {
        let category_id = form.category_id.trim().parse::<i32>().unwrap_or(0);
        let unit_cost = crate::validation::parse_money(&form.unit_cost).unwrap_or_default();
        let sale_price = crate::validation::parse_money(&form.sale_price).unwrap_or_default();
        let display_order = form.display_order.trim().parse::<i32>().unwrap_or(0);

        runtime::block_on(async {
            let client = self.client().await?;
            let updated = client
                .execute(
                    "UPDATE products
                     SET category_id = $1, name = $2, description = $3, unit_cost = $4,
                         sale_price = $5, available = $6, display_order = $7
                     WHERE id = $8 AND archived_at IS NULL",
                    &[
                        &category_id,
                        &form.name.trim(),
                        &form.description.trim(),
                        &unit_cost,
                        &sale_price,
                        &form.available,
                        &display_order,
                        &product_id,
                    ],
                )
                .await?;
            Ok(updated > 0)
        })
    }

    /// Sets the availability flag of a product (quick toggle).
    pub fn set_product_availability(&self, product_id: i32, available: bool) -> AppResult<bool> {
        runtime::block_on(async {
            let client = self.client().await?;
            let updated = client
                .execute(
                    "UPDATE products SET available = $1 WHERE id = $2 AND archived_at IS NULL",
                    &[&available, &product_id],
                )
                .await?;
            Ok(updated > 0)
        })
    }

    /// Whether any order line references the product.
    pub fn product_has_orders(&self, product_id: i32) -> AppResult<bool> {
        runtime::block_on(async {
            let client = self.client().await?;
            let row = client
                .query_one(
                    "SELECT EXISTS (SELECT 1 FROM order_items WHERE product_id = $1)",
                    &[&product_id],
                )
                .await?;
            Ok(row.get(0))
        })
    }

    /// Removes a product from the menu table. Returns `Ok(true)` when a row
    /// was deleted. Callers must check [`Self::product_has_orders`] first:
    /// products with orders are archived instead of deleted.
    pub fn delete_product(&self, product_id: i32) -> AppResult<bool> {
        runtime::block_on(async {
            let client = self.client().await?;
            let deleted = client
                .execute("DELETE FROM products WHERE id = $1", &[&product_id])
                .await?;
            Ok(deleted > 0)
        })
    }

    /// Soft-deletes a product by stamping `archived_at`.
    pub fn archive_product(&self, product_id: i32) -> AppResult<bool> {
        runtime::block_on(async {
            let client = self.client().await?;
            let updated = client
                .execute(
                    "UPDATE products SET archived_at = now() WHERE id = $1 AND archived_at IS NULL",
                    &[&product_id],
                )
                .await?;
            Ok(updated > 0)
        })
    }

    /// Restores an archived product (clears `archived_at`).
    pub fn restore_product(&self, product_id: i32) -> AppResult<bool> {
        runtime::block_on(async {
            let client = self.client().await?;
            let updated = client
                .execute(
                    "UPDATE products SET archived_at = NULL WHERE id = $1 AND archived_at IS NOT NULL",
                    &[&product_id],
                )
                .await?;
            Ok(updated > 0)
        })
    }

    // ------------------------------------------------ category management (private)

    /// Lists every category with its product count (including archived
    /// products, so the delete rule stays accurate).
    pub fn list_categories(&self) -> AppResult<Vec<crate::model::Category>> {
        runtime::block_on(async {
            let client = self.client().await?;
            let rows = client
                .query(
                    "SELECT c.id, c.name, c.description, c.display_order, c.hidden,
                            COUNT(p.id) AS product_count
                     FROM categories c
                     LEFT JOIN products p ON p.category_id = c.id
                     GROUP BY c.id
                     ORDER BY c.display_order, c.name",
                    &[],
                )
                .await?;
            Ok(rows
                .iter()
                .map(|row| crate::model::Category {
                    id: row.get("id"),
                    name: row.get("name"),
                    description: row.get("description"),
                    display_order: row.get("display_order"),
                    hidden: row.get("hidden"),
                    product_count: row.get("product_count"),
                })
                .collect())
        })
    }

    /// Inserts a category; returns its id.
    pub fn create_category(&self, form: &crate::model::CategoryForm) -> AppResult<i32> {
        let display_order = form.display_order.trim().parse::<i32>().unwrap_or(0);
        runtime::block_on(async {
            let client = self.client().await?;
            let row = client
                .query_one(
                    "INSERT INTO categories (name, description, display_order)
                     VALUES ($1, $2, $3) RETURNING id",
                    &[&form.name.trim(), &form.description.trim(), &display_order],
                )
                .await?;
            Ok(row.get(0))
        })
    }

    /// Renames / reorders / shows or hides a category.
    pub fn update_category(
        &self,
        category_id: i32,
        form: &crate::model::CategoryForm,
        hidden: Option<bool>,
    ) -> AppResult<bool> {
        let display_order = form.display_order.trim().parse::<i32>().unwrap_or(0);
        runtime::block_on(async {
            let client = self.client().await?;
            let updated = if let Some(hidden) = hidden {
                client
                    .execute(
                        "UPDATE categories SET name = $1, description = $2, display_order = $3, hidden = $4
                         WHERE id = $5",
                        &[&form.name.trim(), &form.description.trim(), &display_order, &hidden, &category_id],
                    )
                    .await?
            } else {
                client
                    .execute(
                        "UPDATE categories SET name = $1, description = $2, display_order = $3
                         WHERE id = $4",
                        &[&form.name.trim(), &form.description.trim(), &display_order, &category_id],
                    )
                    .await?
            };
            Ok(updated > 0)
        })
    }

    /// Deletes a category only when no product references it. Returns:
    /// `Ok(true)` deleted, `Ok(false)` not found, `Err` when in use.
    pub fn delete_category(&self, category_id: i32) -> AppResult<bool> {
        runtime::block_on(async {
            let client = self.client().await?;
            let in_use = client
                .query_one(
                    "SELECT COUNT(*) FROM products WHERE category_id = $1",
                    &[&category_id],
                )
                .await?;
            let product_count: i64 = in_use.get(0);
            if product_count > 0 {
                return Err(AppError::Validation(vec![crate::error::ValidationError {
                    field: "category_id".to_string(),
                    message: format!(
                        "category cannot be deleted: {} product(s) still use it",
                        product_count
                    ),
                }]));
            }
            let deleted = client
                .execute("DELETE FROM categories WHERE id = $1", &[&category_id])
                .await?;
            Ok(deleted > 0)
        })
    }

    // ---------------------------------------------------------------- audit

    /// Appends one entry to the audit trail of staff mutations. Failures are
    /// logged but never break the user-facing operation.
    pub fn record_audit(
        &self,
        username: &str,
        action: &str,
        entity: &str,
        entity_id: Option<&str>,
        detail: &str,
    ) {
        let username = username.to_string();
        let action = action.to_string();
        let entity = entity.to_string();
        let entity_id = entity_id.map(str::to_string);
        let detail = detail.to_string();
        let result = runtime::block_on(async {
            let client = self.client().await?;
            client
                .execute(
                    "INSERT INTO audit_log (username, action, entity, entity_id, detail)
                     VALUES ($1, $2, $3, $4, $5)",
                    &[&username, &action, &entity, &entity_id, &detail],
                )
                .await?;
            Ok::<(), AppError>(())
        });
        if let Err(error) = result {
            tracing::warn!(error = %error, "failed to record audit entry");
        }
    }
}

// ---------------------------------------------------------------------- helpers

fn decimal_from_row(row: &tokio_postgres::Row, column: &str) -> Decimal {
    row.try_get::<_, Decimal>(column).unwrap_or_default()
}

/// Maps a product row (with or without the `archived` column) to a model.
fn product_from_row(row: &tokio_postgres::Row) -> Product {
    Product {
        id: row.get("id"),
        category_id: row.get("category_id"),
        category_name: row.get("category_name"),
        name: row.get("name"),
        description: row.get("description"),
        unit_cost: decimal_from_row(row, "unit_cost"),
        sale_price: decimal_from_row(row, "sale_price"),
        available: row.get("available"),
        display_order: row.get("display_order"),
        archived: row.try_get::<_, bool>("archived").unwrap_or(false),
    }
}

/// Builds the ORDER BY expression for the product list from a whitelist.
///
/// Unknown or missing values fall back to the default menu ordering. Only
/// fixed SQL fragments are ever produced; user input never reaches this.
fn product_order_expression(sort: &str, direction: &str) -> String {
    let column = match sort {
        "name" => "LOWER(p.name)",
        "category" => "c.name, p.display_order",
        "unit_cost" => "p.unit_cost",
        "sale_price" => "p.sale_price",
        "margin" => "(p.sale_price - p.unit_cost)",
        _ => "p.display_order, LOWER(p.name)",
    };
    let direction = if direction.eq_ignore_ascii_case("desc") {
        "DESC"
    } else {
        "ASC"
    };
    format!("{} {}", column, direction)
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