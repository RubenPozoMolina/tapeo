//! HTML template rendering

use crate::models::{Category, DailyReport, ProductReport, CategoryReport, Order, OrderItem, OrderStatus};
/// Helper type for order display
pub struct OrderInfo {
    pub order: Order,
    pub items: Vec<OrderItem>,
}

use crate::validation::escape_html;
use std::collections::HashMap;

// ============================================================================
// Layout Components
// ============================================================================

fn public_header() -> String {
    r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Tapeo - Fresh Food, Delivered</title>
    <link rel="stylesheet" href="/static/css/main.css">
</head>
<body class="public-page">
    <header class="site-header">
        <div class="header-content">
            <h1 class="logo">🍽️ Tapeo</h1>
            <p class="tagline">Fresh Food, Fast Delivery</p>
        </div>
        <nav class="main-nav">
            <a href="/" class="nav-brand">Home</a>
            <a href="/menu" class="nav-link">Menu</a>
            <a href="/cart" class="nav-link cart-link">Cart</a>
            <a href="/admin/login" class="nav-link staff-link">Staff Login</a>
        </nav>
    </header>
    <main class="main-content">
"##.to_string()
}

fn public_footer() -> String {
    r#"</main>
    <footer class="site-footer">
        <div class="footer-content">
            <p>&copy; Tapeo Takeaway - Fresh Food, Fast Delivery</p>
            <p>Questions? Call us at <a href="tel:+1234567890">123-456-7890</a></p>
        </div>
    </footer>
    <script src="/static/js/cart.js"></script>
</body>
</html>"#.to_string()
}

fn admin_header(username: &str) -> String {
    format!(r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Tapeo Admin</title>
    <link rel="stylesheet" href="/static/css/main.css">
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body class="admin-page">
    <aside class="admin-sidebar">
        <div class="sidebar-header">
            <h2>🍽️ Tapeo Admin</h2>
            <p>Logged in as: <strong>{}</strong></p>
        </div>
        <nav class="admin-nav">
            <a href="/admin" class="nav-item">📊 Dashboard</a>
            <a href="/admin/orders" class="nav-item">📦 Orders</a>
            <a href="/admin/reports" class="nav-item">📈 Reports</a>
            <a href="/admin/logout" class="nav-item logout">🚪 Logout</a>
        </nav>
    </aside>
    <main class="admin-main">
"##, escape_html(username))
}

fn admin_footer() -> String {
    r#"</main>
    </body>
</html>"#.to_string()
}

// ============================================================================
// Public Area Templates
// ============================================================================

pub fn render_menu(categories: &[Category], products_by_category: &HashMap<i32, Vec<&Product>>) -> String {
    let mut categories_html = String::new();
    
    for category in categories {
        let cat_name = escape_html(&category.name);
        let cat_id = category.id;
        
        if let Some(products) = products_by_category.get(&cat_id) {
            let mut products_html = String::new();
            for product in products.iter() {
                products_html.push_str(&render_product_card(product));
            }
            
            categories_html.push_str(&format!(r##"<section class="category-section" id="category-{}">
                <h2 class="category-title">{}</h2>
                <div class="products-grid">
                    {}
                </div>
            </section>
"##, cat_id, cat_name, products_html));
        }
    }
    
    format!(r#"{}{}{}"#, public_header(), categories_html, public_footer())
}

fn render_product_card(product: &crate::models::Product) -> String {
    let escaped_name = escape_html(&product.name);
    let escaped_desc = product.description
        .as_ref()
        .map(|d| escape_html(d))
        .unwrap_or_else(|| "Delicious item".to_string());
    
    let price_str = product.price.to_string();
    
    format!(r##"
<article class="product-card">
    <div class="product-info">
        <h3 class="product-title">{}</h3>
        <p class="product-description">{}</p>
        <div class="product-footer">
            <span class="product-price">${}</span>
            <button class="btn btn-add-cart" 
                    data-product-id="{}" 
                    data-product-name="{}"
                    data-price="{}"
                    aria-label="Add {} to cart">
                + Add to Cart
            </button>
        </div>
    </div>
</article>
"##, 
        escaped_name,
        escaped_desc,
        price_str,
        product.id,
        product.name.replace('"', ""),
        price_str,
        escaped_name
    )
}

pub fn render_cart() -> String {
    format!(r#"{}
<div class="cart-page">
    <h1>🛒 Your Cart</h1>
    <div class="cart-container">
        <div class="cart-items" id="cart-items">
            <!-- Cart items loaded via JavaScript -->
            <p class="cart-empty">Your cart is empty. <a href="/menu">Browse menu</a></p>
        </div>
        <div class="cart-summary">
            <h2>Order Summary</h2>
            <div class="summary-row">
                <span>Subtotal:</span>
                <span id="cart-total">$0.00</span>
            </div>
            <hr>
            <div class="cart-actions">
                <p>Ready to checkout? <a href="/submit-order" class="btn btn-primary">Proceed to Checkout</a></p>
            </div>
        </div>
    </div>
</div>
{}"#, public_header(), public_footer())
}

pub fn render_confirmation(order_number: &str) -> String {
    format!(r#"{}
<div class="confirmation-page">
    <h1>🎉 Order Confirmed!</h1>
    <p class="confirmation-message">Thank you for your order.</p>
    <div class="order-details">
        <h2>Your Order Number</h2>
        <p class="order-number">{}</p>
        <p>Please show this number when picking up your order.</p>
    </div>
    <div class="confirmation-actions">
        <a href="/menu" class="btn btn-primary">Order More</a>
        <a href="/cart" class="btn">View Cart</a>
    </div>
</div>
{}"#, public_header(), escape_html(order_number), public_footer())
}

pub fn render_order_form(name: &str, phone: &str, pickup_time: &str, notes: &str, errors: &[String]) -> String {
    let errors_html = if !errors.is_empty() {
        let mut html = String::from("<div class=\"error-messages\"><h3>Please fix the following errors:</h3><ul>");
        for error in errors {
            html.push_str(&format!("<li>{}</li>", error));
        }
        html.push_str("</ul></div>");
        html
    } else {
        String::new()
    };

    format!(r#"{}
<div class="checkout-page">
    <h1>📝 Complete Your Order</h1>
    {}
    <form class="order-form" action="/submit-order" method="POST" id="order-form">
        <div class="form-group">
            <label for="customer_name">Full Name *</label>
            <input type="text" id="customer_name" name="customer_name" value="{}" required>
        </div>
        <div class="form-group">
            <label for="phone">Phone Number *</label>
            <input type="tel" id="phone" name="phone" value="{}" required>
        </div>
        <div class="form-group">
            <label for="pickup_time">Pickup Time *</label>
            <input type="datetime-local" id="pickup_time" name="pickup_time" value="{}" required>
        </div>
        <div class="form-group">
            <label for="notes">Special Instructions (optional)</label>
            <textarea id="notes" name="notes" rows="3" maxlength="1000">{}</textarea>
        </div>
        <input type="hidden" name="items" id="hidden-items" value="{{\"items\":{{}}}}">
        <button type="submit" class="btn btn-primary btn-block">Place Order</button>
    </form>
    <div class="checkout-actions">
        <a href="/cart" class="btn">Back to Cart</a>
    </div>
</div>
{}"#, 
        public_header(), 
        errors_html, 
        name, 
        phone, 
        pickup_time,
        notes,
        public_footer()
    )
}

// ============================================================================
// Admin Area Templates
// ============================================================================

pub fn render_login(error: Option<&str>) -> String {
    let error_html = if let Some(msg) = error {
        format!(r#"<div class="error-message"><p>{}</p></div>"#, escape_html(msg))
    } else {
        String::new()
    };

    format!(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Staff Login - Tapeo Admin</title>
    <link rel="stylesheet" href="/static/css/main.css">
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body class="login-page">
    <div class="login-container">
        <div class="login-box">
            <h1>🍽️ Tapeo Staff Login</h1>
            {}
            <form class="login-form" action="/admin/login" method="POST">
                <div class="form-group">
                    <label for="username">Username</label>
                    <input type="text" id="username" name="username" required autofocus>
                </div>
                <div class="form-group">
                    <label for="password">Password</label>
                    <input type="password" id="password" name="password" required>
                </div>
                <button type="submit" class="btn btn-primary btn-block">Login</button>
            </form>
            <p class="login-link"><a href="/">&larr; Back to home</a></p>
        </div>
    </div>
</body>
</html>"#, error_html)
}

pub fn render_dashboard(username: &str, message: Option<&str>) -> String {
    let message_html = if let Some(msg) = message {
        format!(r#"<div class="success-message"><p>{}</p></div>"#, escape_html(msg))
    } else {
        String::new()
    };

    format!(r#"{}
<div class="dashboard-page">
    <h1>👋 Welcome, {}!</h1>
    {}
    <div class="dashboard-grid">
        <div class="dashboard-card">
            <h2>📦 Recent Orders</h2>
            <p>Manage and track your orders</p>
            <a href="/admin/orders" class="btn btn-primary">View Orders</a>
        </div>
        <div class="dashboard-card">
            <h2>📈 Cost Reports</h2>
            <p>View daily summaries and product breakdowns</p>
            <a href="/admin/reports" class="btn btn-primary">View Reports</a>
        </div>
        <div class="dashboard-card">
            <h2>📊 Export Data</h2>
            <p>Download order data as CSV</p>
            <a href="/admin/reports?export=csv" class="btn btn-secondary">Export CSV</a>
        </div>
    </div>
</div>
{}"#, 
        admin_header(username), 
        escape_html(username),
        message_html, 
        admin_footer()
    )
}

pub fn render_reports(
    username: &str,
    daily_report: &[DailyReport],
    product_report: &[ProductReport],
    category_report: &[CategoryReport],
    start_date: String,
    end_date: String,
) -> String {
    // Daily report table
    let mut daily_rows = String::new();
    for row in daily_report {
        daily_rows.push_str(&format!(r#"<tr>
            <td>{}</td>
            <td>${}</td>
            <td>${}</td>
            <td>${}</td>
            <td>{}</td>
        </tr>"#,
            escape_html(&row.date),
            row.total_cost,
            row.total_revenue,
            row.total_margin,
            row.order_count
        ));
    }
    if daily_rows.is_empty() {
        daily_rows = r#"<tr><td colspan="5">No orders found for this period</td></tr>"#.to_string();
    }

    // Product report table
    let mut product_rows = String::new();
    for row in product_report {
        product_rows.push_str(&format!(r#"<tr>
            <td>{}</td>
            <td>{}</td>
            <td>${}</td>
            <td>${}</td>
            <td>${}</td>
        </tr>"#,
            row.product_id,
            escape_html(&row.product_name),
            row.total_revenue,
            row.total_cost,
            row.total_margin
        ));
    }
    if product_rows.is_empty() {
        product_rows = r#"<tr><td colspan="5">No product data found</td></tr>"#.to_string();
    }

    // Category report table
    let mut category_rows = String::new();
    for row in category_report {
        category_rows.push_str(&format!(r#"<tr>
            <td>{}</td>
            <td>{}</td>
            <td>{}</td>
            <td>${}</td>
            <td>${}</td>
            <td>${}</td>
        </tr>"#,
            row.category_id,
            escape_html(&row.category_name),
            row.total_items,
            row.total_revenue,
            row.total_cost,
            row.total_margin
        ));
    }
    if category_rows.is_empty() {
        category_rows = r#"<tr><td colspan="6">No category data found</td></tr>"#.to_string();
    }

    format!(r#"{}
<div class="reports-page">
    <h1>📈 Cost Reports</h1>
    
    <form class="date-range-form" action="/admin/reports" method="GET">
        <div class="form-row">
            <div class="form-group">
                <label for="start">Start Date</label>
                <input type="date" id="start" name="start" value="{}" required>
            </div>
            <div class="form-group">
                <label for="end">End Date</label>
                <input type="date" id="end" name="end" value="{}" required>
            </div>
            <div class="form-group">
                <button type="submit" class="btn btn-primary">Filter</button>
                <a href="/admin/reports" class="btn btn-secondary">Reset</a>
            </div>
        </div>
    </form>

    <div class="report-section">
        <h2>Daily Summary</h2>
        <div class="date-actions">
            <a href="/admin/export.csv?start={}&end={}" class="btn btn-secondary">Export CSV</a>
        </div>
        <table class="report-table">
            <thead>
                <tr>
                    <th>Date</th>
                    <th>Total Cost</th>
                    <th>Total Revenue</th>
                    <th>Margin</th>
                    <th>Orders</th>
                </tr>
            </thead>
            <tbody>
                {}
            </tbody>
        </table>
    </div>

    <div class="report-section">
        <h2>Product Breakdown</h2>
        <table class="report-table">
            <thead>
                <tr>
                    <th>ID</th>
                    <th>Product</th>
                    <th>Revenue</th>
                    <th>Cost</th>
                    <th>Margin</th>
                </tr>
            </thead>
            <tbody>
                {}
            </tbody>
        </table>
    </div>

    <div class="report-section">
        <h2>Category Breakdown</h2>
        <table class="report-table">
            <thead>
                <tr>
                    <th>ID</th>
                    <th>Category</th>
                    <th>Items Sold</th>
                    <th>Revenue</th>
                    <th>Cost</th>
                    <th>Margin</th>
                </tr>
            </thead>
            <tbody>
                {}
            </tbody>
        </table>
    </div>
</div>
{}"#, 
        admin_header(username),
        start_date, end_date,
        start_date, end_date,
        daily_rows,
        product_rows,
        category_rows,
        admin_footer()
    )
}

pub fn render_orders(username: &str, orders_with_items: Vec<OrderInfo>) -> String {
    let mut orders_html = String::new();
    
    for info in orders_with_items {
    let order = info.order;
    let items = info.items;
        let status_class = match order.status {
            OrderStatus::Received => "status-received",
            OrderStatus::Preparing => "status-preparing",
            OrderStatus::Ready => "status-ready",
            OrderStatus::Delivered => "status-delivered",
            OrderStatus::Cancelled => "status-cancelled",
        };

        let mut items_rows = String::new();
        for item in items {
            items_rows.push_str(&format!(r#"<tr>
                <td>{}</td>
                <td>{}</td>
                <td>{}</td>
                <td>${}</td>
                <td>${}</td>
            </tr>"#,
                item.product_id,
                escape_html(&item.product_name),
                item.quantity,
                item.unit_price,
                item.margin
            ));
        }

        orders_html.push_str(&format!(r#"<div class="order-card">
            <div class="order-header">
                <div>
                    <h3>Order #</h3>
                    <p class="order-number">{order_num}</p>
                </div>
                <div class="order-meta">
                    <p><strong>Pickup:</strong> {pickup_time}</p>
                    <p><strong>Customer:</strong> {customer_name}</p>
                    <p><strong>Phone:</strong> {phone}</p>
                </div>
                <div class="order-status">
                    <select class="status-select" data-order-id="{order_id}">
                        <option value="received" {selected_received}>Received</option>
                        <option value="preparing" {selected_preparing}>Preparing</option>
                        <option value="ready" {selected_ready}>Ready</option>
                        <option value="delivered" {selected_delivered}>Delivered</option>
                        <option value="cancelled" {selected_cancelled}>Cancelled</option>
                    </select>
                </div>
            </div>
            <div class="order-items">
                <table class="order-items-table">
                    <thead>
                        <tr>
                            <th>ID</th>
                            <th>Product</th>
                            <th>Qty</th>
                            <th>Price</th>
                            <th>Margin</th>
                        </tr>
                    </thead>
                    <tbody>
                        {items_rows}
                    </tbody>
                </table>
            </div>
            <div class="order-footer">
                <div class="order-total">
                    <p><strong>Total:</strong> ${total_revenue}</p>
                    <p><strong>Margin:</strong> ${total_margin}</p>
                </div>
                <form action="/admin/update-status" method="POST" class="status-form">
                    <input type="hidden" name="order_id" value="{order_id}">
                </form>
            </div>
        </div>"#,
            order_num = escape_html(&order.order_number),
            pickup_time = order.pickup_time,
            customer_name = escape_html(&order.customer_name),
            phone = order.phone,
            order_id = order.id,
            selected_received = if matches!(order.status, OrderStatus::Received) { "selected" } else { "" },
            selected_preparing = if matches!(order.status, OrderStatus::Preparing) { "selected" } else { "" },
            selected_ready = if matches!(order.status, OrderStatus::Ready) { "selected" } else { "" },
            selected_delivered = if matches!(order.status, OrderStatus::Delivered) { "selected" } else { "" },
            selected_cancelled = if matches!(order.status, OrderStatus::Cancelled) { "selected" } else { "" },
            items_rows = items_rows,
            total_revenue = order.total_revenue,
            total_margin = order.total_margin
        ));
    }

    if orders_html.is_empty() {
        orders_html = r#"<p>No orders found. Orders will appear here when customers place them.</p>"#.to_string();
    }

    format!(r#"{}
<div class="orders-page">
    <h1>📦 All Orders</h1>
    <div class="orders-list">
        {orders_html}
    </div>
</div>
{}"#, 
        admin_header(username),
        admin_footer()
    )
}

// Re-export Product for use in templates
pub use crate::models::Product;
