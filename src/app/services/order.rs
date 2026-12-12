//! Order service
//! 
//! Handles order creation and management.

use deadpool_postgres::Pool;
use uuid::Uuid;
use rust_decimal::Decimal;
use chrono::Utc;
use crate::app::models::{Order, OrderItem, CreateOrderRequest, OrderStatus};
use crate::app::error::AppError;
use tracing::{info, error, instrument};

/// Service for order operations
pub struct OrderService {
    pool: Pool,
}

impl OrderService {
    /// Create a new order service
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    /// Create a new order
    #[instrument(name = "create_order", skip(self, request))]
    pub async fn create_order(&self, request: CreateOrderRequest) -> Result<Order, AppError> {
        info!(
            customer = %request.customer_name,
            items_count = request.items.len(),
            "Creating new order"
        );

        let runtime = tokio::runtime::Handle::current();
        let pool = self.pool.clone();
        
        runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;

            let order_id = Uuid::new_v4();
            let order_number = format!("ORD-{}", Uuid::new_v4().as_simple());
            let pickup_time = match chrono::DateTime::parse_from_rfc3339(&request.pickup_time) {
            Ok(dt) => dt.with_timezone(&Utc),
            Err(_) => Utc::now(),
        };
            let now = Utc::now();

            // Insert the order
            client
                .execute(
                    "
                    INSERT INTO orders (
                        id, order_number, customer_name, customer_phone,
                        pickup_time, notes, status, total_revenue, total_cost,
                        created_at, updated_at
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                    ",
                    &[
                        &order_id,
                        &order_number,
                        &request.customer_name,
                        &request.customer_phone,
                        &pickup_time,
                        &request.notes.as_ref().map(|s| s.as_str()).unwrap_or(""),
                        &"received",
                        &Decimal::ZERO,
                        &Decimal::ZERO,
                        &now,
                        &now,
                    ],
                )
                .await
                .map_err(|e| {
                    error!("Failed to create order: {}", e);
                    AppError::Database(e.to_string())
                })?;

            // Insert order items
            let mut total_revenue = Decimal::ZERO;
            let mut total_cost = Decimal::ZERO;
            
            for item in &request.items {
                let item_id = Uuid::new_v4();
                let quantity = item.quantity as i32;
                
                // Get product price and cost
                let product_row = client
                    .query_one(
                        "SELECT price, cost FROM products WHERE id = $1",
                        &[&item.product_id.parse::<Uuid>().map_err(|_| AppError::InvalidParameter("product_id".to_string()))?],
                    )
                    .await
                    .map_err(|e| AppError::Database(format!("Product not found: {}", e)))?;
                
                let unit_price: Decimal = product_row.get("price");
                let unit_cost: Decimal = product_row.get("cost");
                
                total_revenue += unit_price * Decimal::from(quantity);
                total_cost += unit_cost * Decimal::from(quantity);

                client
                    .execute(
                        "
                        INSERT INTO order_items (
                            id, order_id, product_id, quantity,
                            unit_price, unit_cost, created_at
                        ) VALUES ($1, $2, $3, $4, $5, $6, $7)
                        ",
                        &[
                            &item_id,
                            &order_id,
                            &item.product_id.parse::<Uuid>().map_err(|_| AppError::InvalidParameter("product_id".to_string()))?,
                            &quantity,
                            &unit_price,
                            &unit_cost,
                            &now,
                        ],
                    )
                    .await
                    .map_err(|e| {
                        error!("Failed to create order item: {}", e);
                        AppError::Database(e.to_string())
                    })?;
            }

            // Update order totals
            client
                .execute(
                    "UPDATE orders SET total_revenue = $1, total_cost = $2 WHERE id = $3",
                    &[&total_revenue, &total_cost, &order_id],
                )
                .await
                .map_err(|e| {
                    error!("Failed to update order totals: {}", e);
                    AppError::Database(e.to_string())
                })?;

            // Fetch the created order
            Self::fetch_order(&client, &order_number).await
        })
    }

    /// Get an order by order number
    pub async fn get_order(&self, order_number: &str) -> Result<Order, AppError> {
        let runtime = tokio::runtime::Handle::current();
        let pool = self.pool.clone();
        let order_number = order_number.to_string();
        
        runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;
            
            Self::fetch_order(&client, &order_number).await
        })
    }

    /// Update order status
    pub async fn update_order_status(&self, order_number: &str, new_status: &str) -> Result<Order, AppError> {
        let runtime = tokio::runtime::Handle::current();
        let pool = self.pool.clone();
        let order_number = order_number.to_string();
        let new_status = new_status.to_string();
        
        runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;

            let order_id = client
                .query_one(
                    "SELECT id FROM orders WHERE order_number = $1",
                    &[&order_number],
                )
                .await
                .map_err(|_| AppError::NotFound(order_number.clone()))?;

            let order_id: Uuid = order_id.get("id");

            client
                .execute(
                    "UPDATE orders SET status = $1, updated_at = $2 WHERE id = $3",
                    &[&new_status, &Utc::now(), &order_id],
                )
                .await
                .map_err(|e| {
                    error!("Failed to update order status: {}", e);
                    AppError::Database(e.to_string())
                })?;

            Self::fetch_order(&client, &order_number).await
        })
    }

    /// List all orders
    pub async fn list_orders(&self, limit: i64) -> Result<Vec<Order>, AppError> {
        let runtime = tokio::runtime::Handle::current();
        let pool = self.pool.clone();
        
        runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;

            let rows = client
                .query(
                    "
                    SELECT id, order_number, customer_name, customer_phone,
                           pickup_time, notes, status, total_revenue, total_cost,
                           created_at
                    FROM orders
                    ORDER BY created_at DESC
                    LIMIT $1
                    ",
                    &[&limit],
                )
                .await
                .map_err(|e| {
                    error!("Failed to list orders: {}", e);
                    AppError::Database(e.to_string())
                })?;

            let orders = rows
                .into_iter()
                .map(|row| {
                    let status: String = row.get("status");
                    let status = match status.as_str() {
                        "received" => OrderStatus::Received,
                        "preparing" => OrderStatus::Preparing,
                        "ready" => OrderStatus::Ready,
                        "delivered" => OrderStatus::Delivered,
                        "cancelled" => OrderStatus::Cancelled,
                        _ => OrderStatus::Received,
                    };

                    Order {
                        id: row.get("id"),
                        order_number: row.get("order_number"),
                        customer_name: row.get("customer_name"),
                        customer_phone: row.get("customer_phone"),
                        pickup_time: row.get("pickup_time"),
                        notes: row.get("notes"),
                        status,
                        total_revenue: row.get("total_revenue"),
                        total_cost: row.get("total_cost"),
                        created_at: row.get("created_at"),
                        items: vec![],
                    }
                })
                .collect();

            Ok(orders)
        })
    }

    /// Fetch a single order with items
    async fn fetch_order(client: &tokio_postgres::Client, order_number: &str) -> Result<Order, AppError> {
        let row = client
            .query_one(
                "
                SELECT id, order_number, customer_name, customer_phone,
                       pickup_time, notes, status, total_revenue, total_cost,
                       created_at
                FROM orders
                WHERE order_number = $1
                ",
                &[&order_number],
            )
            .await
            .map_err(|_| AppError::NotFound(order_number.to_string()))?;

        let status: String = row.get("status");
        let status = match status.as_str() {
            "received" => OrderStatus::Received,
            "preparing" => OrderStatus::Preparing,
            "ready" => OrderStatus::Ready,
            "delivered" => OrderStatus::Delivered,
            "cancelled" => OrderStatus::Cancelled,
            _ => OrderStatus::Received,
        };

        let order = Order {
            id: row.get("id"),
            order_number: row.get("order_number"),
            customer_name: row.get("customer_name"),
            customer_phone: row.get("customer_phone"),
            pickup_time: row.get("pickup_time"),
            notes: row.get("notes"),
            status,
            total_revenue: row.get("total_revenue"),
            total_cost: row.get("total_cost"),
            created_at: row.get("created_at"),
            items: vec![],
        };

        // Fetch order items
        let item_rows = client
            .query(
                "
                SELECT id, product_id, quantity, unit_price, unit_cost
                FROM order_items
                WHERE order_id = $1
                ",
                &[&order.id],
            )
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let items = item_rows
            .into_iter()
            .map(|row| OrderItem {
                id: row.get("id"),
                order_id: order.id,
                product_id: row.get("product_id"),
                product_name: None,
                quantity: row.get("quantity"),
                unit_price: row.get("unit_price"),
                unit_cost: row.get("unit_cost"),
                created_at: Utc::now(),
            })
            .collect();

        Ok(Order { items, ..order })
    }
}
