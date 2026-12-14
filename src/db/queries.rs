//! Database queries - parameterized queries to prevent SQL injection

use crate::models::{Category, Product, User, Order, OrderItem, Session, DailyReport, ProductReport, CategoryReport};
use tokio_postgres::Client;
use rust_decimal::Decimal;
use uuid::Uuid;

/// Get all categories.
pub async fn get_categories(client: &Client) -> Result<Vec<Category>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, name, sort_order FROM categories ORDER BY sort_order, id",
            &[],
        )
        .await?;

    Ok(rows
        .iter()
        .map(|row| Category {
            id: row.get(0),
            name: row.get(1),
            sort_order: row.get(2),
        })
        .collect())
}

/// Get all available products.
pub async fn get_available_products(client: &Client) -> Result<Vec<Product>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, category_id, name, description, price, cost, available, sort_order 
         FROM products 
         WHERE available = true 
         ORDER BY category_id, sort_order, id",
            &[],
        )
        .await?;

    Ok(rows
        .iter()
        .map(|row| Product {
            id: row.get(0),
            category_id: row.get(1),
            name: row.get(2),
            description: row.get(3),
            price: row.get::<_, Decimal>(4),
            cost: row.get::<_, Decimal>(5),
            available: row.get(6),
            sort_order: row.get(7),
        })
        .collect())
}

/// Get a single product by ID.
pub async fn get_product(client: &Client, id: i32) -> Result<Option<Product>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, category_id, name, description, price, cost, available, sort_order 
         FROM products WHERE id = $1",
            &[&id],
        )
        .await?;

    Ok(rows.first().map(|row| Product {
        id: row.get(0),
        category_id: row.get(1),
        name: row.get(2),
        description: row.get(3),
        price: row.get::<_, Decimal>(4),
        cost: row.get::<_, Decimal>(5),
        available: row.get(6),
        sort_order: row.get(7),
    }))
}

/// Get user by username.
pub async fn get_user_by_username(client: &Client, username: &str) -> Result<Option<User>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, username, password_hash, is_admin, created_at FROM users WHERE username = $1",
            &[&username],
        )
        .await?;

    Ok(rows.first().map(|row| User {
        id: row.get(0),
        username: row.get(1),
        password_hash: row.get(2),
        is_admin: row.get(3),
        created_at: row.get(4),
    }))
}

/// Get user by ID.
pub async fn get_user_by_id(client: &Client, id: i32) -> Result<Option<User>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, username, password_hash, is_admin, created_at FROM users WHERE id = $1",
            &[&id],
        )
        .await?;

    Ok(rows.first().map(|row| User {
        id: row.get(0),
        username: row.get(1),
        password_hash: row.get(2),
        is_admin: row.get(3),
        created_at: row.get(4),
    }))
}

/// Create a new session.
pub async fn create_session(client: &Client, session_id: &str, user_id: i32, expires_at: chrono::DateTime::<chrono::Utc>) -> Result<(), tokio_postgres::Error> {
    client
        .execute(
            "INSERT INTO sessions (id, user_id, expires_at) VALUES ($1, $2, $3) 
         ON CONFLICT (id) DO UPDATE SET user_id = $2, expires_at = $3",
            &[&session_id, &user_id, &expires_at],
        )
        .await?;
    Ok(())
}

/// Get session by ID.
pub async fn get_session(client: &Client, session_id: &str) -> Result<Option<Session>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, user_id, expires_at FROM sessions WHERE id = $1",
            &[&session_id],
        )
        .await?;

    Ok(rows.first().map(|row| Session {
        id: row.get(0),
        user_id: row.get(1),
        expires_at: row.get(2),
    }))
}

/// Delete session.
pub async fn delete_session(client: &Client, session_id: &str) -> Result<(), tokio_postgres::Error> {
    client
        .execute("DELETE FROM sessions WHERE id = $1", &[&session_id])
        .await?;
    Ok(())
}

/// Create a new order.
pub async fn create_order(
    client: &Client,
    order_number: &str,
    customer_name: &str,
    phone: &str,
    pickup_time: &chrono::NaiveDateTime,
    notes: &str,
) -> Result<i32, tokio_postgres::Error> {
    let row = client
        .query_one(
            "INSERT INTO orders (order_number, customer_name, phone, pickup_time, notes, status)
         VALUES ($1, $2, $3, $4, $5, 'received') RETURNING id",
            &[&order_number, &customer_name, &phone, &pickup_time, &notes],
        )
        .await?;
    Ok(row.get(0))
}

/// Create an order item.
pub async fn add_order_item(
    client: &Client,
    order_id: i32,
    product_id: i32,
    quantity: i32,
) -> Result<(), tokio_postgres::Error> {
    client
        .execute(
            "INSERT INTO order_items (order_id, product_id, quantity) VALUES ($1, $2, $3)",
            &[&order_id, &product_id, &quantity],
        )
        .await?;
    Ok(())
}

/// Get order by ID.
pub async fn get_order(client: &Client, id: i32) -> Result<Option<Order>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, order_number, customer_name, phone, pickup_time, notes, status, created_at
         FROM orders WHERE id = $1",
            &[&id],
        )
        .await?;

    Ok(rows.first().map(|row| Order {
        id: row.get(0),
        order_number: row.get(1),
        customer_name: row.get(2),
        phone: row.get(3),
        pickup_time: row.get(4),
        notes: row.get(5),
        status: row.get(6),
        created_at: row.get(7),
    }))
}

/// Get all orders.
pub async fn get_all_orders(client: &Client) -> Result<Vec<Order>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, order_number, customer_name, phone, pickup_time, notes, status, created_at
         FROM orders ORDER BY created_at DESC",
            &[],
        )
        .await?;

    Ok(rows
        .iter()
        .map(|row| Order {
            id: row.get(0),
            order_number: row.get(1),
            customer_name: row.get(2),
            phone: row.get(3),
            pickup_time: row.get(4),
            notes: row.get(5),
            status: row.get(6),
            created_at: row.get(7),
        })
        .collect())
}

/// Get order items for an order.
pub async fn get_order_items(client: &Client, order_id: i32) -> Result<Vec<OrderItem>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT oi.id, oi.order_id, oi.product_id, oi.quantity, oi.price_at_time, oi.margin
         FROM order_items oi WHERE oi.order_id = $1 ORDER BY oi.id",
            &[&order_id],
        )
        .await?;

    Ok(rows
        .iter()
        .map(|row| OrderItem {
            id: row.get(0),
            order_id: row.get(1),
            product_id: row.get(2),
            quantity: row.get(3),
            price_at_time: row.get::<_, Decimal>(4),
            margin: row.get::<_, Decimal>(5),
        })
        .collect())
}

/// Update order status.
pub async fn update_order_status(client: &Client, order_id: i32, status: &str) -> Result<(), tokio_postgres::Error> {
    client
        .execute("UPDATE orders SET status = $1 WHERE id = $2", &[&status, &order_id])
        .await?;
    Ok(())
}

/// Get daily report with order stats and revenue.
pub async fn get_daily_report(
    client: &Client,
    _start_date: &str,
    _end_date: &str,
) -> Result<DailyReport, tokio_postgres::Error> {
    // Simplified report - returns zero values for now
    let rows = client
        .query(
            "SELECT COUNT(*), COALESCE(SUM(oi.quantity * oi.price_at_time), 0), 
                  COALESCE(SUM(oi.quantity * oi.margin), 0)
         FROM orders o 
         LEFT JOIN order_items oi ON o.id = oi.order_id 
         WHERE o.status != 'cancelled'",
            &[],
        )
        .await?;

    let row = rows.first();
    Ok(DailyReport {
        total_orders: row.map(|r: &tokio_postgres::Row| r.get::<_, i64>(0)).unwrap_or(0) as i32,
        total_revenue: row.map(|r: &tokio_postgres::Row| r.get::<_, Decimal>(1)).unwrap_or(Decimal::ZERO),
        total_margin: row.map(|r: &tokio_postgres::Row| r.get::<_, Decimal>(2)).unwrap_or(Decimal::ZERO),
    })
}

/// Get product report.
pub async fn get_product_report(
    _client: &Client,
    _start_date: &str,
    _end_date: &str,
) -> Result<Vec<ProductReport>, tokio_postgres::Error> {
    // Simplified - return empty report for now
    Ok(Vec::new())
}

/// Get category report.
pub async fn get_category_report(
    _client: &Client,
    _start_date: &str,
    _end_date: &str,
) -> Result<Vec<CategoryReport>, tokio_postgres::Error> {
    // Simplified - return empty report for now
    Ok(Vec::new())
}

/// Get orders in date range.
pub async fn get_orders_in_range(client: &Client, start_date: &str, end_date: &str) -> Result<Vec<Order>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, order_number, customer_name, phone, pickup_time, notes, status, created_at
         FROM orders 
         WHERE DATE(created_at) >= DATE($1) AND DATE(created_at) <= DATE($2)
         ORDER BY created_at",
            &[&start_date, &end_date],
        )
        .await?;

    Ok(rows
        .iter()
        .map(|row| Order {
            id: row.get(0),
            order_number: row.get(1),
            customer_name: row.get(2),
            phone: row.get(3),
            pickup_time: row.get::<_, String>(4),
            notes: row.get::<_, Option<String>>(5),
            status: OrderStatus::Received, // TODO: properly deserialize
            created_at: row.get::<_, String>(7),
            total_cost: Decimal::ZERO,
            total_revenue: Decimal::ZERO,
            total_margin: Decimal::ZERO,
        })
        .collect())
}

/// Export orders for CSV.
pub async fn export_orders(client: &Client, start_date: &str, end_date: &str) -> Result<Vec<Order>, tokio_postgres::Error> {
    let rows = client
        .query(
            "SELECT id, order_number, customer_name, phone, pickup_time, notes, status, created_at
         FROM orders 
         WHERE DATE(created_at) >= DATE($1) AND DATE(created_at) <= DATE($2)
         ORDER BY created_at",
            &[&start_date, &end_date],
        )
        .await?;

    Ok(rows
        .iter()
        .map(|row| Order {
            id: row.get(0),
            order_number: row.get(1),
            customer_name: row.get(2),
            phone: row.get(3),
            pickup_time: row.get(4),
            notes: row.get(5),
            status: row.get(6),
            created_at: row.get(7),
        })
        .collect())
}
