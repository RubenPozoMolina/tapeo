//! HTTP request handlers.

use std::io::Cursor;
use tiny_http::{Request, Response, Header};
use serde_json::json;
use crate::errors::AppResult;
use crate::models::CreateOrder;

pub struct Handlers;

impl Handlers {
    pub fn new(_pool: crate::db::DbPool) -> Self {
        Self
    }

    pub fn health(&self, _req: &Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        Ok(Response::from_string("OK"))
    }

    pub fn menu(&self, _req: &Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        Ok(Response::from_string(r#"{"products":[]}"#))
    }

    pub fn home(&self, _req: &Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        let content = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Home - Tapeo</title>
    <link rel="stylesheet" href="/static/css/variables.css">
    <link rel="stylesheet" href="/static/css/main.css">
    <link rel="stylesheet" href="/static/css/components.css">
</head>
<body>
    <header class="site-header">
        <nav class="site-nav">
            <a href="/" class="site-logo">Tapeo</a>
            <a href="/menu" class="nav-link">Menu</a>
            <a href="/cart" class="nav-link">Cart</a>
            <a href="/admin/login" class="nav-link">Staff</a>
        </nav>
    </header>
    <main class="content">
        <div class="hero-section">
            <h1 class="hero-title">Fresh Food, Quick Pickup</h1>
            <p class="hero-tagline">Delicious take-away food, ready when you are.</p>
            <a href="/menu" class="btn btn-primary btn-lg">Order Now</a>
        </div>
        <section class="how-it-works-section">
            <h2 class="section-title">How It Works</h2>
            <div class="step-card"><h3>1. Browse Menu</h3></div>
            <div class="step-card"><h3>2. Place Order</h3></div>
            <div class="step-card"><h3>3. Quick Pickup</h3></div>
        </section>
    </main>
    <footer class="site-footer">
        <p>Tapeo &copy; 2024</p>
    </footer>
</body>
</html>"#;
        Ok(Response::from_string(content).with_status_code(200))
    }

    pub fn menu_page(&self, _req: &Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        let content = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Menu - Tapeo</title>
    <link rel="stylesheet" href="/static/css/variables.css">
    <link rel="stylesheet" href="/static/css/main.css">
    <link rel="stylesheet" href="/static/css/components.css">
</head>
<body>
    <header class="site-header">
        <nav class="site-nav">
            <a href="/" class="site-logo">Tapeo</a>
            <a href="/menu" class="nav-link">Menu</a>
            <a href="/cart" class="nav-link">Cart</a>
        </nav>
    </header>
    <main class="content">
        <h1>Our Menu</h1>
        <div id="products-container" class="products-grid"></div>
    </main>
    <aside class="cart-drawer" id="cart-drawer"></aside>
    <script src="/static/js/public.js"></script>
    <script src="/static/js/cart.js"></script>
</body>
</html>"#;
        Ok(Response::from_string(content).with_status_code(200))
    }

    pub fn admin_login(&self, _req: &Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        let content = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Admin Login - Tapeo</title>
    <link rel="stylesheet" href="/static/css/variables.css">
    <link rel="stylesheet" href="/static/css/main.css">
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body>
    <div class="login-container">
        <div class="login-card">
            <h1>Admin Login</h1>
            <form action="/admin/login" method="POST" class="login-form">
                <input type="text" name="username" placeholder="Username" required>
                <input type="password" name="password" placeholder="Password" required>
                <button type="submit" class="btn btn-primary">Sign In</button>
            </form>
            <a href="/">Back to Home</a>
        </div>
    </div>
</body>
</html>"#;
        Ok(Response::from_string(content).with_status_code(200))
    }

    pub fn dashboard(&self, _req: &Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        let content = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Dashboard - Tapeo Admin</title>
    <link rel="stylesheet" href="/static/css/variables.css">
    <link rel="stylesheet" href="/static/css/main.css">
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body>
    <aside class="sidebar">
        <h1>Tapeo Admin</h1>
        <nav>
            <a href="/admin/dashboard">Dashboard</a>
            <a href="/admin/orders">Orders</a>
            <a href="/admin/reports">Reports</a>
        </nav>
    </aside>
    <main class="admin-content">
        <h1>Dashboard</h1>
        <div class="kpi-grid">
            <div class="kpi-card">
                <span class="kpi-value">0</span>
                <span class="kpi-label">Orders Today</span>
            </div>
            <div class="kpi-card">
                <span class="kpi-value">$0.00</span>
                <span class="kpi-label">Revenue</span>
            </div>
        </div>
    </main>
    <script src="/static/js/admin.js"></script>
</body>
</html>"#;
        Ok(Response::from_string(content).with_status_code(200))
    }

    pub fn order(&self, req: &mut Request) -> AppResult<Response<Cursor<Vec<u8>>>> {
        // Read request body
        let mut body = Vec::new();
        let _ = req.as_reader().read_to_end(&mut body);
        
        // Parse JSON
        let order: CreateOrder = match serde_json::from_slice(&body) {
            Ok(o) => o,
            Err(_) => return Ok(json_response(400, "invalid json")),
        };

        // Validate
        if order.customer_name.trim().len() < 2 {
            return Ok(json_response(400, "invalid name"));
        }
        
        if order.items.is_empty() {
            return Ok(json_response(400, "no items"));
        }

        for item in &order.items {
            if item.quantity < 1 {
                return Ok(json_response(400, "invalid quantity"));
            }
        }

        // Return success
        Ok(json_response(200, "order created"))
    }
}

fn json_response(status: u16, msg: &str) -> Response<Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(&json!({"message": msg})).unwrap();
    let mut response = Response::from_data(body).with_status_code(status);
    response.add_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
    response
}
