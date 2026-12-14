//! Tapeo - Main entry point
//! A simple web application for a take-away food company

use std::env;
use std::io::{Read, Write, BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

struct AppState {
    admin_username: String,
    admin_password: String,
}

impl AppState {
    fn new() -> Self {
        let admin_username = env::var("TAPEO_ADMIN_USERNAME").unwrap_or_else(|_| "admin".to_string());
        let admin_password = env::var("TAPEO_ADMIN_PASSWORD").unwrap_or_else(|_| "changeme".to_string());
        Self { admin_username, admin_password }
    }
}

fn parse_cookie(cookie_header: &str, name: &str) -> Option<String> {
    for pair in cookie_header.split(';') {
        let pair = pair.trim();
        if let Some(val) = pair.strip_prefix(&format!("{}=", name)) {
            return Some(val.to_string());
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let mut result = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    result
}

struct Response {
    status: u16,
    content_type: &'static str,
    headers: Vec<(String, String)>,
    body: String,
}

impl Response {
    fn new(status: u16, content_type: &'static str, body: String) -> Self {
        Self { status, content_type, headers: Vec::new(), body }
    }
    
    fn with_header(mut self, key: String, value: String) -> Self {
        self.headers.push((key, value));
        self
    }
    
    fn ok(body: String) -> Self { Self::new(200, "text/html", body) }
    fn redirect(location: &str) -> Self {
        let body = format!("<html><head><meta http-equiv=\"refresh\" content=\"0;url={}\"></head><body>Redirecting...</body></html>", location);
        Self::new(302, "text/html", body).with_header("Location".into(), location.into())
    }
    fn login_success() -> Self {
        let body = r#"<html><head><meta http-equiv="refresh" content="0;url=/admin/dashboard"></head><body>Logging in...</body></html>"#.to_string();
        Self::new(302, "text/html", body)
            .with_header("Location".into(), "/admin/dashboard".into())
            .with_header("Set-Cookie".into(), "tapeo_session=admin_session; path=/".into())
    }
    
    fn not_found() -> Self { Self::new(404, "text/html", not_found_page()) }
    fn method_not_allowed() -> Self { Self::new(405, "text/plain", "Method not allowed".into()) }
}

fn handle_request(method: &str, path: &str, request_headers: &[(String, String)], body: &[u8], state: &AppState) -> Response {
    let cookie_header = request_headers.iter()
        .find(|(k, _)| k.to_lowercase() == "cookie")
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    
    let session_id: Option<String> = parse_cookie(cookie_header, "tapeo_session");
    let is_logged_in = session_id.as_ref().map(|s| s == "admin_session").unwrap_or(false);

    match method {
        "GET" => match path {
            "/health" | "/api/health" => Response::new(200, "application/json", r#"{"status":"ok"}"#.to_string()),
            "/" => Response::ok(home_page()),
            "/menu" => Response::ok(menu_page()),
            "/cart" => Response::ok(cart_page()),
            "/admin/login" => Response::ok(login_page(None)),
            "/admin/dashboard" => {
                if is_logged_in { Response::ok(dashboard_page()) } else { Response::redirect("/admin/login") }
            }
            "/admin/orders" => {
                if is_logged_in { Response::ok(orders_page()) } else { Response::redirect("/admin/login") }
            }
            "/admin/reports" => {
                if is_logged_in { Response::ok(reports_page()) } else { Response::redirect("/admin/login") }
            }
            "/admin/csv-export" => {
                if !is_logged_in { return Response::redirect("/admin/login"); }
                Response::new(200, "text/csv", csv_export())
            }
            "/admin/logout" => Response::ok(logout_page()),
            path if path.starts_with("/static/") => {
                let file_path = path.trim_start_matches("/static/");
                let full_path = format!("static/{}", file_path);
                match std::fs::read(&full_path) {
                    Ok(content) => {
                        let ext = full_path.rsplit('.').next().unwrap_or("");
                        let ctype = match ext {
                            "css" => "text/css",
                            "js" => "application/javascript",
                            "png" => "image/png",
                            "jpg" | "jpeg" => "image/jpeg",
                            "gif" => "image/gif",
                            "svg" => "image/svg+xml",
                            _ => "application/octet-stream"
                        };
                        Response::new(200, ctype, String::from_utf8_lossy(&content).to_string())
                    },
                    Err(_) => Response::not_found()
                }
            }
            _ => Response::not_found()
        },
        "POST" => match path {
            "/submit-order" => Response::ok(order_confirmation()),
            "/admin/login" => {
                let form_data = std::str::from_utf8(body).unwrap_or("");
                let mut username: String = String::new();
                let mut password: String = String::new();
                
                for kv in form_data.split('&') {
                    if let Some((k, v)) = kv.split_once('=') {
                        if k == "username" { username = url_decode(v); }
                        else if k == "password" { password = v.to_string(); }
                    }
                }

                if username == state.admin_username && password == state.admin_password {
                    Response::login_success()
                } else {
                    Response::ok(login_page(Some("Invalid credentials".to_string())))
                }
            }
            _ => Response::not_found()
        },
        _ => Response::method_not_allowed()
    }
}

fn home_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Welcome</title>
    <link rel="stylesheet" href="/static/css/main.css">
</head>
<body>
    <header>
        <h1>Tapeo</h1>
        <nav>
            <a href="/menu">Menu</a>
            <a href="/cart">Cart</a>
            <a href="/admin/login">Staff Login</a>
        </nav>
    </header>
    <main>
        <h2>Welcome to Tapeo</h2>
        <p>Order delicious take-away food online!</p>
        <a href="/menu" class="btn">Go to Menu</a>
    </main>
    <script src="/static/js/cart.js"></script>
</body>
</html>"#.to_string()
}

fn menu_page() -> String {
    format!(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Menu</title>
    <link rel="stylesheet" href="/static/css/main.css">
</head>
<body>
    <header>
        <h1>Tapeo</h1>
        <nav>
            <a href="/">Home</a>
            <a href="/cart">Cart</a>
            <a href="/admin/login">Staff Login</a>
        </nav>
    </header>
    <main>
        <h2>Menu</h2>
        <div class="products-grid">
            <div class="product">
                <h3>Classic Burger</h3>
                <p class="price">${}</p>
                <button>Add to Cart</button>
            </div>
            <div class="product">
                <h3>Cheese Pizza</h3>
                <p class="price">${}</p>
                <button>Add to Cart</button>
            </div>
            <div class="product">
                <h3>Caesar Salad</h3>
                <p class="price">${}</p>
                <button>Add to Cart</button>
            </div>
            <div class="product">
                <h3>Pad Thai</h3>
                <p class="price">${}</p>
                <button>Add to Cart</button>
            </div>
        </div>
    </main>
    <script src="/static/js/cart.js"></script>
</body>
</html>"#, 8.99, 12.99, 9.99, 11.99)
}

fn cart_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Your Cart</title>
    <link rel="stylesheet" href="/static/css/main.css">
</head>
<body>
    <header>
        <h1>Tapeo</h1>
        <nav>
            <a href="/menu">Menu</a>
            <a href="/">Home</a>
        </nav>
    </header>
    <main>
        <h2>Your Cart</h2>
        <div class="cart-empty">
            <p>Your cart is empty</p>
            <a href="/menu" class="btn">Browse Menu</a>
        </div>
    </main>
</body>
</html>"#.to_string()
}

fn login_page(error: Option<String>) -> String {
    let error_msg = error.map(|e| format!("<p class=\"error\">{}</p>", e)).unwrap_or_default();
    format!(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Admin Login</title>
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body>
    <div class="login-container">
        <h1>Staff Login</h1>
        {}
        <form action="/admin/login" method="POST">
            <div class="form-group">
                <label for="username">Username</label>
                <input type="text" id="username" name="username" required>
            </div>
            <div class="form-group">
                <label for="password">Password</label>
                <input type="password" id="password" name="password" required>
            </div>
            <button type="submit" class="btn btn-primary">Login</button>
        </form>
    </div>
</body>
</html>"#, error_msg)
}

fn redirect_to_login() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Redirecting...</title>
    <meta http-equiv="Refresh" content="0; url=/admin/login">
</head>
<body>
    <p>Redirecting to login...</p>
    <script>window.location = "/admin/login";</script>
</body>
</html>"#.to_string()
}

fn dashboard_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Dashboard</title>
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body class="admin-page">
    <aside class="admin-sidebar">
        <h2>Admin</h2>
        <nav>
            <a href="/admin/dashboard" class="active">Dashboard</a>
            <a href="/admin/orders">Orders</a>
            <a href="/admin/reports">Reports</a>
            <a href="/admin/logout">Logout</a>
        </nav>
    </aside>
    <main class="admin-content">
        <h1>Dashboard</h1>
        <div class="dashboard-grid">
            <div class="dashboard-card"><h2>Total Orders</h2><p class="stat-value">142</p></div>
            <div class="dashboard-card"><h2>Revenue Today</h2><p class="stat-value">$1,234.56</p></div>
            <div class="dashboard-card"><h2>Ready for Pickup</h2><p class="stat-value">5</p></div>
        </div>
    </main>
</body>
</html>"#.to_string()
}

fn orders_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Orders</title>
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body class="admin-page">
    <aside class="admin-sidebar">
        <h2>Admin</h2>
        <nav>
            <a href="/admin/dashboard">Dashboard</a>
            <a href="/admin/orders" class="active">Orders</a>
            <a href="/admin/reports">Reports</a>
            <a href="/admin/logout">Logout</a>
        </nav>
    </aside>
    <main class="admin-content">
        <h1>All Orders</h1>
        <div class="orders-list">
            <div class="order-card">
                <div class="order-header">
                    <h3>Order #<span class="order-number">ORD-001</span></h3>
                    <div class="order-meta">
                        <p>Customer: John Doe</p>
                        <p>Time: 12:30</p>
                    </div>
                    <div class="order-status">
                        <span class="badge status-preparing">Preparing</span>
                    </div>
                </div>
            </div>
            <div class="order-card">
                <div class="order-header">
                    <h3>Order #<span class="order-number">ORD-002</span></h3>
                    <div class="order-meta">
                        <p>Customer: Jane Smith</p>
                        <p>Time: 12:25</p>
                    </div>
                    <div class="order-status">
                        <span class="badge status-ready">Ready</span>
                    </div>
                </div>
            </div>
        </div>
    </main>
</body>
</html>"#.to_string()
}

fn reports_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tapeo - Reports</title>
    <link rel="stylesheet" href="/static/css/admin.css">
</head>
<body class="admin-page">
    <aside class="admin-sidebar">
        <h2>Admin</h2>
        <nav>
            <a href="/admin/dashboard">Dashboard</a>
            <a href="/admin/orders">Orders</a>
            <a href="/admin/reports" class="active">Reports</a>
            <a href="/admin/logout">Logout</a>
        </nav>
    </aside>
    <main class="admin-content">
        <h1>Reports</h1>
        <div class="report-section">
            <h2>Daily Summary</h2>
            <p>Total Revenue: $1,234.56</p>
            <p>Total Orders: 142</p>
            <p>Average Order: $8.69</p>
        </div>
        <div class="report-section">
            <h2>Export</h2>
            <a href="/admin/csv-export" class="btn">Download CSV</a>
        </div>
    </main>
</body>
</html>"#.to_string()
}

fn csv_export() -> String {
    "order_id,customer_name,phone,total,status,created_at\nORD-001,John Doe,555-1234,25.99,prepared,2024-01-15 12:30:00\nORD-002,Jane Smith,555-5678,18.50,ready,2024-01-15 12:25:00".to_string()
}

fn logout_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Logged Out</title>
    <meta http-equiv="Refresh" content="0; url=/admin/login">
</head>
<body>
    <script>
        document.cookie = "tapeo_session=; path=/; expires=Thu, 01 Jan 1970 00:00:00 UTC";
        window.location = "/admin/login";
    </script>
</body>
</html>"#.to_string()
}

fn order_confirmation() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Order Confirmed</title>
    <link rel="stylesheet" href="/static/css/main.css">
</head>
<body>
    <header><h1>Tapeo</h1></header>
    <main>
        <h2>Order Confirmed!</h2>
        <p>Thank you for your order #ORD-2024-001</p>
        <p>Please show this number when picking up.</p>
        <a href="/menu" class="btn">Order More</a>
    </main>
</body>
</html>"#.to_string()
}

fn not_found_page() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>404 Not Found</title>
</head>
<body>
    <h1>404 - Page Not Found</h1>
    <p>The requested page does not exist.</p>
    <a href="/">Go Home</a>
</body>
</html>"#.to_string()
}

fn send_response(stream: &mut TcpStream, resp: Response) {
    let mut response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\n",
        resp.status,
        match resp.status {
            200 => "OK",
            302 => "Found",
            404 => "Not Found",
            405 => "Method Not Allowed",
            _ => "Unknown"
        },
        resp.content_type
    );
    
    for (key, value) in &resp.headers {
        response.push_str(&format!("{}: {}\r\n", key, value));
    }
    
    response.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n", resp.body.len()));
    response.push_str(&resp.body);
    
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream, state: Arc<AppState>) {
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap_or(());
    stream.set_write_timeout(Some(Duration::from_secs(30))).unwrap_or(());
    
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    
    let request_line = request_line.trim();
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    let method = parts.get(0).copied().unwrap_or("GET");
    let path = parts.get(1).copied().unwrap_or("/");
    
    let mut headers = Vec::new();
    let mut content_length: usize = 0;
    let mut buf = String::new();
    
    loop {
        buf.clear();
        if reader.read_line(&mut buf).is_err() {
            break;
        }
        let line = buf.trim();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_string();
            let val = v.trim().to_string();
            if key.to_lowercase() == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
            headers.push((key, val));
        }
    }
    
    let mut body = Vec::new();
    if content_length > 0 {
        let bytes_to_read = content_length.min(8192);
        body.resize(bytes_to_read, 0);
        let _ = reader.read(&mut body);
    }
    
    let response = handle_request(method, path, &headers, &body, &state);
    send_response(&mut stream, response);
}

fn main() {
    let listen_addr = env::var("TAPEO_LISTEN_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let state: Arc<AppState> = Arc::new(AppState::new());
    
    println!("Starting Tapeo application on {}", listen_addr);

    let listener = TcpListener::bind(&listen_addr).expect("Failed to bind");
    println!("Server listening on {}", listen_addr);
    
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    handle_client(stream, state);
                });
            }
            Err(e) => {
                eprintln!("Connection failed: {}", e);
            }
        }
    }
}
