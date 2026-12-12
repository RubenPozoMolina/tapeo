//! HTML template generation
//! 
//! Server-side rendering with automatic HTML escaping.

use crate::app::models::{Category, Product};
use crate::security::escape_html;

/// Escape HTML in a string
fn escape(s: &str) -> String {
    escape_html(s)
}

/// Generate a full HTML page
pub fn page(title: &str, body: &str) -> String {
    let title_escaped = escape(title);
    format!(
        "<!DOCTYPE html>
<html lang=\"en\">
<head>
    <meta charset=\"UTF-8\">
    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">
    <title>{}</title>
    <link rel=\"stylesheet\" href=\"/static/css/main.css\">
    <link rel=\"stylesheet\" href=\"/static/css/public.css\">
</head>
<body>
    {}
    <script src=\"/static/js/app.js\" type=\"module\"></script>
</body>
</html>",
        title_escaped, body
    )
}

/// Index page body
pub fn index_body() -> String {
    "<main class=\"container\">
    <header class=\"hero\">
        <h1>Tapeo</h1>
        <p>Your favorite take-away food, delivered to your door</p>
        <a href=\"/menu\" class=\"btn btn-primary\">Browse Menu</a>
    </header>
    
    <section class=\"features\">
        <div class=\"feature\">
            <h2>Easy Ordering</h2>
            <p>Browse our menu, add items to your cart, and order in minutes.</p>
        </div>
        <div class=\"feature\">
            <h2>Fast Pickup</h2>
            <p>Schedule your pickup time and skip the wait.</p>
        </div>
        <div class=\"feature\">
            <h2>Quality Food</h2>
            <p>Fresh ingredients, delicious recipes, made with love.</p>
        </div>
    </section>
</main>".to_string()
}

/// Menu page body
pub fn menu_body(categories: &[(Category, Vec<Product>)]) -> String {
    let mut category_html = String::new();
    
    for (category, products) in categories {
        let mut product_items = String::new();
        
        for product in products {
            let desc = product.description.as_ref()
                .map(|d| escape(d))
                .unwrap_or_default();
            let price_str = product.price.to_string();
            
            let product_html = format!(
                "<div class=\"product-card\" data-id=\"{id}\">
        <h3>{name}</h3>
        <p>{desc}</p>
        <div class=\"price\">${price}</div>
        <button onclick=\"addToCart(&#39;{id}&#39;, 1)\" class=\"btn btn-secondary\">Add to Cart</button>
    </div>",
                id = product.id.to_string(),
                name = escape(&product.name),
                desc = desc,
                price = price_str
            );
            product_items.push_str(&product_html);
        }
        
        let cat_html = format!(
            "<section class=\"category\">
        <h2>{name}</h2>
        <div class=\"products-grid\">{products}</div>
    </section>",
            name = escape(&category.name),
            products = product_items
        );
        category_html.push_str(&cat_html);
    }
    
    format!(
        "<main class=\"container\">
    <h1>Our Menu</h1>
    {}
</main>
<script src=\"/static/js/public.js\" type=\"module\"></script>",
        category_html
    )
}

/// Order confirmation page HTML
pub fn order_confirmation_html(order_number: &str, pickup_time: &str) -> String {
    format!(
        "<main class=\"container\">
    <div class=\"confirmation\">
        <h1>Order Confirmed!</h1>
        <p>Thank you for your order.</p>
        <div class=\"order-details\">
            <p><strong>Order Number:</strong> {num}</p>
            <p><strong>Pickup Time:</strong> {time}</p>
        </div>
        <a href=\"/menu\" class=\"btn btn-primary\">Order More</a>
    </div>
</main>",
        num = escape(order_number),
        time = escape(pickup_time)
    )
}

/// Login page body (without page wrapper - for embedded use)
pub fn login_body(csrf_token: &str) -> String {
    format!(
        "<main class=\"container login-container\">
    <form id=\"login-form\" class=\"login-form\">
        <h1>Staff Login</h1>
        <input type=\"hidden\" name=\"csrf_token\" value=\"{token}\">
        
        <div class=\"form-group\">
            <label for=\"username\">Username</label>
            <input type=\"text\" id=\"username\" name=\"username\" required autocomplete=\"username\">
        </div>
        
        <div class=\"form-group\">
            <label for=\"password\">Password</label>
            <input type=\"password\" id=\"password\" name=\"password\" required autocomplete=\"current-password\">
        </div>
        
        <div id=\"error-message\" class=\"error-message\" style=\"display: none;\"></div>
        
        <button type=\"submit\" class=\"btn btn-primary\">Login</button>
    </form>
</main>
<script src=\"/static/js/private.js\" type=\"module\"></script>",
        token = escape(csrf_token)
    )
}

/// Create the full login page with optional error message
pub fn login_page(error: Option<&str>) -> String {
    let csrf_token = escape_html(&crate::security::generate_csrf_token());
    let body = if let Some(msg) = error {
        format!("<div class=\"error-message\">{}</div>\n{}", escape_html(msg), login_body(&csrf_token))
    } else {
        login_body(&csrf_token)
    };
    page("Staff Login", &body)
}

/// Dashboard page body
pub fn dashboard_body() -> String {
    "<main class=\"container\">
    <h1>Dashboard</h1>
    <nav class=\"dashboard-nav\">
        <a href=\"/private/reports\" class=\"nav-card\">
            <h2>Cost Reports</h2>
            <p>View and export financial reports</p>
        </a>
        <a href=\"/private/orders\" class=\"nav-card\">
            <h2>Orders</h2>
            <p>View and manage customer orders</p>
        </a>
    </nav>
</main>".to_string()
}

/// Report page body
pub fn report_body(summary: &str, table_html: &str) -> String {
    format!(
        "<main class=\"container\">
    <h1>Cost Report</h1>
    <div class=\"report-controls\">
        <form id=\"date-range-form\" method=\"GET\">
            <label for=\"from\">From:</label>
            <input type=\"date\" id=\"from\" name=\"from\" required>
            <label for=\"to\">To:</label>
            <input type=\"date\" id=\"to\" name=\"to\" required>
            <button type=\"submit\" class=\"btn btn-primary\">Generate</button>
        </form>
        <a id=\"export-csv\" href=\"#\" class=\"btn\">Export CSV</a>
    </div>
    <div id=\"report-section-summary\">{summary}</div>
    <div id=\"report-section-table\">{table_html}</div>
</main>",
        summary = summary,
        table_html = table_html
    )
}

/// Orders list page body
pub fn orders_list_body(orders: &str) -> String {
    format!(
        "<main class=\"container\">
    <h1>Orders</h1>
    <div class=\"orders-list\">{orders}</div>
</main>",
        orders = orders
    )
}

/// Empty page body (for placeholders)
pub fn empty_body() -> String {
    "<main class=\"container\">
    <h1>Coming Soon</h1>
    <p>This feature is still under development.</p>
</main>".to_string()
}
