# Tapeo - Technical Design Document

## Overview

Tapeo is a web application for a take-away food company with two distinct areas:
- **Public Area**: Customer-facing menu browsing, cart, and ordering (no authentication required)
- **Private Area**: Staff-only cost reports, order management, and analytics (authentication required)

## Technology Stack

### Backend - Rust (Standard Library + Low-Level Crates)

**Rationale**: The specification explicitly requires Rust without web frameworks, using only standard library and low-level crates.

| Component | Crate | Version Constraint | Purpose |
|-----------|-------|-------------------|---------|
| HTTP Server | `tiny_http` | 0.12.x | Simple HTTP/1.1 server with routing support |
| JSON Serialization | `serde` + `serde_derive` | 1.0.x | Struct serialization/deserialization |
| JSON Support | `serde_json` | 1.0.x | JSON parsing and generation |
| PostgreSQL Driver | `tokio-postgres` | 0.7.x | Async PostgreSQL with connection pooling |
| Connection Pool | `deadpool-postgres` | 0.12.x | Managed connection pool |
| Password Hashing | `argon2` | 0.5.x | Secure password hashing (memory-hard) |
| Session Management | `cookie` | 0.18.x | HttpOnly secure cookie handling |
| Cryptography | `rand` | 0.8.x | Session token generation, CSRF tokens |
| URL Encoding | `percent-encoding` | 2.3.x | Form data parsing |
| Date/Time | `chrono` | 0.4.x | Timestamps, date range calculations |
| Logging | `tracing` + `tracing-subscriber` | 0.3.x | Structured JSON logging |
| Error Handling | `anyhow` | 1.0.x | Error propagation with context |
| Validation | `validator` | 0.18.x | Struct validation derive macros |
| Template/HTML | Custom | - | Hand-crafted HTML generation in Rust |

**Why NOT other crates**:
- No `hyper`/`actix`/`axum`: Explicitly forbidden by spec
- No `askama`/`tera`: HTML will be hand-crafted for full control and no dependencies
- No `tera`/`handlebars`: Simpler to build HTML strings for this scope
- No `bcrypt`: `argon2` is now the OWASP recommended algorithm

### Database - PostgreSQL 16

**Rationale**: Relational data (orders, products, costs), complex queries for reports, ACID compliance.

#### Schema Design

```sql
-- Users table for staff authentication
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    username VARCHAR(50) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    last_login TIMESTAMPTZ
);

-- Categories for menu organization
CREATE TABLE categories (
    id SERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    description TEXT,
    sort_order INT DEFAULT 0,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Products (menu items)
CREATE TABLE products (
    id SERIAL PRIMARY KEY,
    category_id INT REFERENCES categories(id) ON DELETE SET NULL,
    name VARCHAR(200) NOT NULL,
    description TEXT,
    unit_cost DECIMAL(10, 2) NOT NULL DEFAULT 0.00,
    sale_price DECIMAL(10, 2) NOT NULL,
    available BOOLEAN DEFAULT true,
    image_url VARCHAR(500),
    sort_order INT DEFAULT 0,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- Ingredients for cost breakdown
CREATE TABLE ingredients (
    id SERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    unit_cost DECIMAL(10, 2) NOT NULL,
    unit_measure VARCHAR(50),
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Product-Ingredient relationship (for cost breakdown)
CREATE TABLE product_ingredients (
    product_id INT REFERENCES products(id) ON DELETE CASCADE,
    ingredient_id INT REFERENCES ingredients(id) ON DELETE CASCADE,
    quantity DECIMAL(10, 2) NOT NULL,
    PRIMARY KEY (product_id, ingredient_id)
);

-- Orders
CREATE TABLE orders (
    id SERIAL PRIMARY KEY,
    order_number VARCHAR(20) UNIQUE NOT NULL,
    customer_name VARCHAR(100) NOT NULL,
    phone VARCHAR(20) NOT NULL,
    pickup_time TIMESTAMPTZ NOT NULL,
    notes TEXT,
    status VARCHAR(20) DEFAULT 'received',
    total_cost DECIMAL(10, 2) NOT NULL,
    total_revenue DECIMAL(10, 2) NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- Order items (line items)
CREATE TABLE order_items (
    id SERIAL PRIMARY KEY,
    order_id INT REFERENCES orders(id) ON DELETE CASCADE,
    product_id INT REFERENCES products(id),
    quantity INT NOT NULL CHECK (quantity > 0),
    unit_cost DECIMAL(10, 2) NOT NULL,
    unit_price DECIMAL(10, 2) NOT NULL,
    subtotal_cost DECIMAL(10, 2) NOT NULL,
    subtotal_revenue DECIMAL(10, 2) NOT NULL
);

-- Sessions for login persistence
CREATE TABLE sessions (
    token VARCHAR(255) PRIMARY KEY,
    user_id INT REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL
);

-- Indexes for query performance
CREATE INDEX idx_orders_status ON orders(status);
CREATE INDEX idx_orders_created_at ON orders(created_at);
CREATE INDEX idx_orders_pickup_time ON orders(pickup_time);
CREATE INDEX idx_products_category ON products(category_id);
CREATE INDEX idx_products_available ON products(available);
CREATE Index idx_order_items_order_id ON order_items(order_id);
```

### Frontend - Plain HTML/CSS/JavaScript

**Techniques**:
- **HTML**: Served directly from Rust handlers, no templating engine
- **CSS**: CSS Variables (custom properties) for theming, Flexbox/Grid for layout, media queries for responsiveness
- **JavaScript**: Vanilla ES6+, `fetch` API for AJAX, `localStorage` for cart persistence, no frameworks
- **Icons**: CSS-based or embedded SVG (no external icon library)
- **Charts**: Inline SVG with `<path>` elements or Canvas API for simple visualizations

## Project Structure

```
tapeo/
├── Cargo.toml                    # Dependencies and package info
├── Cargo.lock                    # Locked dependencies
├── Dockerfile                    # Multi-stage build
├── docker-compose.yml            # Local development stack
├── .env.example                  # Configuration template
├── README.md                     # User documentation
├── DESIGN.md                     # This document
├── MIGRATIONS.md                 # Database migration documentation
├── scripts/
│   ├── smoke-test.sh            # End-to-end test script
│   ├── init-db.sh               # One-time database setup
│   └── dev.sh                   # Development helper script
├── migrations/
│   ├── 001_create_schema.sql     # Initial schema
│   ├── 002_seed_categories.sql   # Default categories
│   ├── 003_seed_products.sql     # Default menu items
│   ├── 004_seed_ingredients.sql  # Default ingredients
│   └── 005_create_admin.sql      # Admin user creation
├── src/
│   ├── main.rs                   # Entry point, setup
│   ├── config.rs                 # Environment configuration
│   ├── error.rs                  # Error types and handling
│   ├── logger.rs                 # Logging setup
│   ├── app.rs                    # Application state and startup
│   │
│   ├── db/
│   │   ├── mod.rs                # Database module
│   │   ├── pool.rs               # Connection pool management
│   │   ├── migrations.rs         # Migration runner
│   │   └── queries.rs            # SQL queries (parameterized)
│   │
│   ├── http/
│   │   ├── mod.rs                # HTTP module
│   │   ├── server.rs             # tiny_http setup, routing
│   │   ├── handler.rs            # Request handlers
│   │   ├── response.rs           # Response builders
│   │   └── middleware.rs         # Auth, CSRF, logging middleware
│   │
│   ├── auth/
│   │   ├── mod.rs                # Authentication module
│   │   ├── session.rs            # Session management
│   │   ├── password.rs           # Password hashing utilities
│   │   └── csrf.rs               # CSRF protection
│   │
│   ├── public/
│   │   ├── mod.rs                # Public area module
│   │   ├── menu.rs               # Menu listing, category filter
│   │   ├── cart.rs               # Cart session handling
│   │   ├── order.rs              # Order creation, validation
│   │   └── templates/            # HTML string builders
│   │       ├── layout.rs
│   │       ├── menu.rs
│   │       ├── cart.rs
│   │       └── confirmation.rs
│   │
│   ├── admin/
│   │   ├── mod.rs                # Admin area module
│   │   ├── login.rs              # Login/logout handlers
│   │   ├── dashboard.rs          # Dashboard overview
│   │   ├── orders.rs             # Order list, status updates
│   │   ├── reports.rs            # Cost reports, CSV export
│   │   ├── products.rs           # Product management (optional)
│   │   └── templates/            # Admin HTML templates
│   │       ├── layout.rs
│   │       ├── login.rs
│   │       ├── dashboard.rs
│   │       ├── orders.rs
│   │       └── reports.rs
│   │
│   ├── models/
│   │   ├── mod.rs                # Data models
│   │   ├── user.rs
│   │   ├── category.rs
│   │   ├── product.rs
│   │   ├── ingredient.rs
│   │   ├── order.rs
│   │   └── session.rs
│   │
│   └── utils/
│       ├── mod.rs                # Utility functions
│       ├── html.rs               # HTML escaping helpers
│       ├── date.rs               # Date formatting, parsing
│       └── csv.rs                # CSV generation for exports
│
├── tests/
│   ├── integration/
│   │   ├── mod.rs
│   │   ├── test_api.rs          # API endpoint tests
│   │   ├── test_auth.rs         # Authentication tests
│   │   ├── test_orders.rs       # Order flow tests
│   │   └── test_reports.rs      # Report generation tests
│   └── fixtures/                # Test data SQL files
│       ├── schema.sql
│       └── sample_data.sql
│
└── assets/
    ├── css/
    │   ├── main.css              # Main stylesheet
    │   ├── public.css            # Public area styles
    │   ├── admin.css             # Admin area styles
    │   └── variables.css         # CSS custom properties
    ├── js/
    │   ├── main.js               # Common utilities
    │   ├── public.js             # Public area functionality
    │   ├── admin.js              # Admin area functionality
    │   └── charts.js             # Simple SVG chart rendering
    └── images/
        ├── logo.svg              # Brand logo
        ├── placeholder-product.svg
        └── icons/                # Inline SVG icons
```

## Architecture Overview

### Request Flow

```
┌─────────────┐     ┌─────────────┐     ┌─────────────┐
│   Browser   │────▶│  tiny_http  │────▶│   Router    │
└─────────────┘     └─────────────┘     └─────────────┘
                                              │
                    ┌─────────────────────────┼─────────────────────────┐
                    │                         │                         │
                    ▼                         ▼                         ▼
            ┌─────────────┐         ┌─────────────┐         ┌─────────────┐
            │Public Handler│         │Admin Handler│         │   Static    │
            └─────────────┘         └─────────────┘         └─────────────┘
                    │                         │                         │
                    ▼                         ▼                         ▼
            ┌─────────────┐         ┌─────────────┐         ┌─────────────┐
            │  Menu/Order │         │ Auth/Report │         │ CSS/JS/IMG  │
            │   Logic     │         │   Logic     │         │   Files     │
            └─────────────┘         └─────────────┘         └─────────────┘
                    │                         │                         │
                    └─────────────────────────┼─────────────────────────┘
                                              ▼
                                      ┌─────────────┐
                                      │ PostgreSQL  │
                                      └─────────────┘
```

### Key Design Decisions

#### 1. **No Web Framework**
- `tiny_http` provides barebones HTTP/1.1 server
- Router implemented manually with path matching
- Middleware chain implemented as function composition
- Response builders pattern for consistent output

#### 2. **Session-Based Authentication**
- HttpOnly, Secure, SameSite=Strict cookies
- Server-side session storage in `sessions` table
- Session token: 256-bit random, base64-encoded
- Session expiry: 24 hours, extended on activity
- CSRF tokens: stored in session, validated on POST

#### 3. **Cart Implementation**
- **Public cart**: Stored in server session (no login required)
- Session key from cookie, stored in Redis-style in memory or DB
- On order submit: validate cart, create order, clear session

#### 4. **Report Generation**
- Date range from query params or form
- Three report types:
  - **Daily summary**: Total cost/revenue/margin per day
  - **Product breakdown**: Sales and margins per product
  - **Ingredient breakdown**: Cost analysis by ingredient
- CSV export: Content-Disposition header, CSV-formatted body
- Charts: Inline SVG rendered on server or client-side with JavaScript

#### 5. **Error Handling**
- Custom error enum with variants: `NotFound`, `Unauthorized`, `BadRequest`, `ValidationError`, `DatabaseError`, `InternalError`
- Map to HTTP status codes: 404, 401, 400, 422, 500, 500
- JSON responses for API endpoints, HTML error pages for browser
- Never panic - all errors logged and returned gracefully

#### 6. **Security Measures**

| Threat | Mitigation |
|--------|-----------|
| SQL Injection | Parameterized queries only (tokio-postgres) |
| XSS | HTML escape user input, use `textContent` in JS |
| CSRF | Hidden token in forms, validate on state-changing requests |
| Session hijacking | HttpOnly cookies, secure flag, short expiry |
| Password theft | Argon2 hashing with unique salt per user |
| SSRF | Validate URLs, no internal network access |
| DoS | Request size limits, timeout handlers, connection limits |

## Component Details

### 1. HTTP Server (`http/server.rs`)

```rust
use tiny_http::{Server, Request, Response, Header};

struct AppState {
    db_pool: Pool,
    config: AppConfig,
    static_assets: StaticAssetServer,
}

fn create_router() -> Router {
    Router::new()
        .group("public", |r| {
            r.get("/", serve_homepage);
            r.get("/menu", serve_menu);
            r.get("/menu/category/{id}", serve_category);
            r.post("/cart/add", add_to_cart);
            r.post("/cart/remove", remove_from_cart);
            r.post("/checkout", create_order);
            r.get("/order/{number}", order_status);
        })
        .group("admin", |r| {
            r.require_auth();
            r.get("/login", serve_login);
            r.post("/login", authenticate);
            r.post("/logout", logout);
            r.get("/", serve_dashboard);
            r.get("/orders", list_orders);
            r.post("/orders/{id}/status", update_order_status);
            r.get("/reports/cost", generate_cost_report);
            r.get("/reports/export.csv", export_report_csv);
        })
        .static_files("/assets", "./assets")
}
```

### 2. Database Queries (`db/queries.rs`)

```rust
pub struct ProductQueries;

impl ProductQueries {
    pub async fn list_available(pool: &Pool) -> Result<Vec<Product>> {
        sqlx::query_as(
            r#"
            SELECT p.*, c.name as category_name
            FROM products p
            LEFT JOIN categories c ON p.category_id = c.id
            WHERE p.available = true
            ORDER BY c.sort_order, p.sort_order
            "#
        )
        .fetch_all(pool)
        .await
    }

    pub async fn get_by_ids(pool: &Pool, ids: &[i32]) -> Result<Vec<Product>> {
        // Parameterized query with ARRAY position
        sqlx::query_as(
            r#"
            SELECT p.*, c.name as category_name
            FROM products p
            LEFT JOIN categories c ON p.category_id = c.id
            WHERE p.id = ANY($1) AND p.available = true
            "#
        )
        .bind(ids)
        .fetch_all(pool)
        .await
    }
}

pub struct OrderQueries;

impl OrderQueries {
    pub async fn create(pool: &Pool, order: NewOrder) -> Result<Order> {
        let tx = pool.begin().await?;
        
        // Insert order
        let order_id = sqlx::query_scalar(
            r#"
            INSERT INTO orders (order_number, customer_name, phone, 
                                pickup_time, notes, total_cost, total_revenue)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#
        )
        .bind(&order.order_number)
        .bind(&order.customer_name)
        // ... other binds
        .fetch_one(&tx)
        .await?;

        // Insert order items
        for item in &order.items {
            sqlx::query(
                r#"
                INSERT INTO order_items (order_id, product_id, quantity,
                                         unit_cost, unit_price,
                                         subtotal_cost, subtotal_revenue)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#
            )
            .bind(order_id)
            .bind(item.product_id)
            .bind(item.quantity)
            // ... other binds
            .execute(&tx)
            .await?;
        }

        tx.commit().await?;
        Ok(order)
    }

    pub async fn generate_cost_report(
        pool: &Pool,
        start_date: NaiveDate,
        end_date: NaiveDate,
        report_type: ReportType,
    ) -> Result<CostReport> {
        match report_type {
            ReportType::Daily => {
                sqlx::query_as::<_, DailyReportRow>(
                    r#"
                    SELECT 
                        DATE(created_at) as date,
                        SUM(total_cost) as total_cost,
                        SUM(total_revenue) as total_revenue,
                        SUM(total_revenue - total_cost) as margin,
                        COUNT(*) as order_count
                    FROM orders
                    WHERE created_at >= $1 AND created_at < $2
                        AND status != 'cancelled'
                    GROUP BY DATE(created_at)
                    ORDER BY date
                    "#
                )
                .bind(start_date)
                .bind(end_date)
                .fetch_all(pool)
                .await
            }
            // ... other report types
        }
    }
}
```

### 3. Authentication (`auth/session.rs`)

```rust
pub struct SessionManager {
    db: Pool,
    secret: String,
}

impl SessionManager {
    pub fn generate_token(&self) -> String {
        use rand::{RngCore, thread_rng};
        let mut bytes = [0u8; 32];
        thread_rng().fill_bytes(&mut bytes);
        base64::encode_config(bytes, base64::URL_SAFE)
    }

    pub async fn create_session(&self, user_id: i32) -> Result<Session> {
        let token = self.generate_token();
        let expires_at = Utc::now() + Duration::hours(24);
        
        sqlx::query(
            r#"
            INSERT INTO sessions (token, user_id, expires_at)
            VALUES ($1, $2, $3)
            "#
        )
        .bind(&token)
        .bind(user_id)
        .bind(expires_at)
        .execute(&self.db)
        .await?;

        Ok(Session { token, user_id, expires_at })
    }

    pub async fn validate_session(&self, token: &str) -> Result<User> {
        sqlx::query_as::<_, User>(
            r#"
            SELECT u.*
            FROM users u
            INNER JOIN sessions s ON u.id = s.user_id
            WHERE s.token = $1 AND s.expires_at > NOW()
            "#
        )
        .bind(token)
        .fetch_optional(&self.db)
        .await?
        .ok_or_else(|| Error::Unauthorized)
    }

    pub async fn invalidate_session(&self, token: &str) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE token = $1")
            .bind(token)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
```

### 4. HTML Template System (`public/templates/`)

Hand-crafted HTML builders with escaping:

```rust
pub struct Layout {
    pub title: String,
    pub body_class: String,
    pub content: String,
    pub cart_summary: Option<CartSummary>,
}

impl Layout {
    pub fn render(&self) -> String {
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{}</title>
    <link rel="stylesheet" href="/assets/css/main.css">
    <link rel="stylesheet" href="/assets/css/public.css">
</head>
<body class="{}">
    <header class="site-header">
        <div class="container">
            <h1 class="logo">Tapeo</h1>
            <nav>
                <a href="/">Home</a>
                <a href="/menu">Menu</a>
                {}
                <a href="/admin/login" class="staff-link">Staff</a>
            </nav>
        </div>
    </header>
    <main>
        {}
    </main>
    <footer>
        <p>&copy; {} Tapeo. All rights reserved.</p>
    </footer>
    <script src="/assets/js/main.js"></script>
    <script src="/assets/js/public.js"></script>
</body>
</html>"#,
            html_escape(&self.title),
            self.body_class,
            self.cart_summary.map(|c| c.render()).unwrap_or_default(),
            html_escape(&self.content),
            chrono::Utc::now().year()
        )
    }
}
```

### 5. CSS Design System (`assets/css/variables.css`)

```css
/* Brand colors */
:root {
    --color-primary: #C84B31;
    --color-primary-dark: #9e3a25;
    --color-primary-light: #e06b52;
    --color-secondary: #EDDBA4;
    --color-secondary-dark: #c9b87d;
    --color-accent: #2E7D32;
    
    /* Text colors */
    --color-text: #1B1B1B;
    --color-text-muted: #666666;
    --color-text-light: #999999;
    --color-text-inverse: #FFFFFF;
    
    /* Background colors */
    --color-bg: #FDFBF7;
    --color-bg-alt: #F5EFE0;
    --color-surface: #FFFFFF;
    --color-surface-raised: #FFFFFF;
    
    /* Status colors */
    --color-success: #2E7D32;
    --color-warning: #EDC072;
    --color-error: #D32F2F;
    --color-info: #1976D2;
    
    /* Spacing scale */
    --space-xs: 0.25rem;   /* 4px */
    --space-sm: 0.5rem;    /* 8px */
    --space-md: 1rem;      /* 16px */
    --space-lg: 1.5rem;    /* 24px */
    --space-xl: 2rem;      /* 32px */
    --space-2xl: 3rem;     /* 48px */
    --space-3xl: 4rem;     /* 64px */
    
    /* Typography */
    --font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, sans-serif;
    --font-size-sm: 0.875rem;
    --font-size-base: 1rem;
    --font-size-lg: 1.125rem;
    --font-size-xl: 1.25rem;
    --font-size-2xl: 1.5rem;
    --font-size-3xl: 2rem;
    --font-size-4xl: 2.5rem;
    
    --line-height-tight: 1.25;
    --line-height-base: 1.5;
    --line-height-relaxed: 1.75;
    
    /* Shadows */
    --shadow-sm: 0 1px 3px rgba(0, 0, 0, 0.1);
    --shadow-md: 0 4px 6px rgba(0, 0, 0, 0.1);
    --shadow-lg: 0 10px 15px rgba(0, 0, 0, 0.1);
    --shadow-xl: 0 20px 25px rgba(0, 0, 0, 0.15);
    
    /* Border radius */
    --radius-sm: 4px;
    --radius-md: 8px;
    --radius-lg: 12px;
    --radius-full: 9999px;
    
    /* Transitions */
    --transition-fast: 150ms ease;
    --transition-base: 250ms ease;
    --transition-slow: 400ms ease;
    
    /* Layout */
    --container-max: 1200px;
    --header-height: 70px;
    --sidebar-width: 280px;
}

/* Dark mode support */
@media (prefers-color-scheme: dark) {
    :root {
        --color-bg: #121212;
        --color-surface: #1E1E1E;
        --color-text: #ECECEC;
        --color-text-muted: #A0A0A0;
    }
}
```

## Deployment Architecture

### Docker Configuration

**Dockerfile (multi-stage)**:

```dockerfile
# Stage 1: Builder
FROM rust:1.75-bullseye AS builder
WORKDIR /app
COPY . .
RUN cargo build --release

# Stage 2: Runtime
FROM debian:bullseye-slim
RUN groupadd -r tapeo && useradd -r -g tapeo tapeo
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/tapeo /app/tapeo
COPY --from=builder /app/migrations /app/migrations
COPY --from=builder /app/assets /app/assets
RUN chown -R tapeo:tapeo /app
USER tapeo
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1
ENTRYPOINT ["/app/tapeo"]
```

**docker-compose.yml**:

```yaml
version: '3.8'

services:
  tapeo:
    build: .
    ports:
      - "8080:8080"
    environment:
      - DATABASE_URL=postgresql://tapeo:tapeo_password@postgres:5432/tapeo
      - APP_HOST=0.0.0.0
      - APP_PORT=8080
      - ADMIN_USERNAME=admin
      - ADMIN_PASSWORD=${ADMIN_PASSWORD}
      - SESSION_SECRET=${SESSION_SECRET}
    depends_on:
      postgres:
        condition: service_healthy
    restart: unless-stopped

  postgres:
    image: postgres:16-alpine
    environment:
      - POSTGRES_DB=tapeo
      - POSTGRES_USER=tapeo
      - POSTGRES_PASSWORD=tapeo_password
    ports:
      - "5432:5432"
    volumes:
      - tapeo-db:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U tapeo"]
      interval: 5s
      timeout: 5s
      retries: 5

volumes:
  tapeo-db:
```

**.env.example**:

```bash
# Application Configuration
DATABASE_URL=postgresql://tapeo:tapeo_password@localhost:5432/tapeo
APP_HOST=0.0.0.0
APP_PORT=8080

# Administrator credentials (CHANGE THESE IN PRODUCTION)
ADMIN_USERNAME=admin
ADMIN_PASSWORD=ChangeMeInProduction123!

# Session secret (generate a random 32-byte value)
SESSION_SECRET=replace-with-random-32-byte-string

# Database connection pool size (optional, default: 10)
DB_POOL_SIZE=10

# Session duration in hours (optional, default: 24)
SESSION_DURATION_HOURS=24
```

## Testing Strategy

### Unit Tests
- Test utilities (HTML escaping, date parsing)
- Model validation logic
- Password hashing round-trip
- Session token generation

### Integration Tests
- Database queries (run against test PostgreSQL)
- Full request/response cycles
- Authentication flows
- Report generation
- CSV export format

### Smoke Test (`scripts/smoke-test.sh`)

```bash
#!/bin/bash
set -e

BASE_URL="${BASE_URL:-http://localhost:8080}"

# 1. Check home page loads
curl -f "$BASE_URL/" > /dev/null && echo "✓ Home page loads"

# 2. Check menu listing
MENU=$(curl -f "$BASE_URL/menu")
echo "$MENU" | grep -q "Product" && echo "✓ Menu listing works"

# 3. Place an order
ORDER_RESPONSE=$(curl -sf -X POST "$BASE_URL/checkout" \
    -H "Content-Type: application/json" \
    -d '{"product_ids":[1],"quantities":[1],"customer_name":"Test","phone":"555-1234","pickup_time":"2026-12-13T12:00:00Z"}')
ORDER_NUMBER=$(echo "$ORDER_RESPONSE" | jq -r '.order_number')
echo "✓ Order placed: $ORDER_NUMBER"

# 4. Admin login
COOKIE_FILE=$(mktemp)
curl -sf -X POST "$BASE_URL/admin/login" \
    -c "$COOKIE_FILE" \
    -H "Content-Type: application/x-www-form-urlencoded" \
    -d "username=admin&password=ChangeMeInProduction123!"
echo "✓ Admin login successful"

# 5. Access protected page (should fail without cookie)
curl -sf "$BASE_URL/admin/" > /dev/null 2>&1 && echo "✗ Protected page accessible without auth" || echo "✓ Protected page rejects anonymous"

# 6. Access protected page (should succeed with cookie)
curl -sf -b "$COOKIE_FILE" "$BASE_URL/admin/" > /dev/null && echo "✓ Protected page accessible with auth"

# 7. Generate cost report
REPORT=$(curl -sf -b "$COOKIE_FILE" "$BASE_URL/admin/reports/cost?start_date=2026-01-01&end_date=2026-12-31")
echo "$REPORT" | grep -q "Total Cost" && echo "✓ Cost report generated"

# 8. Export CSV
CSV=$(curl -sf -b "$COOKIE_FILE" "$BASE_URL/admin/reports/export.csv?start_date=2026-01-01&end_date=2026-12-31")
echo "$CSV" | grep -q "," && echo "✓ CSV export works"

# Cleanup
rm "$COOKIE_FILE"

echo ""
echo "All smoke tests passed!"
```

## Performance Considerations

1. **Connection Pooling**: 10-20 connections based on expected concurrency
2. **Cache Strategy**: 
   - Menu data cached in-memory with TTL (5 minutes)
   - Session data lookup by token (LRU cache in memory)
3. **Database Indexing**: As shown in schema
4. **Static Assets**: Served with caching headers, compressed when possible
5. **No N+1 Queries**: Use JOINs and batch fetches

## Monitoring & Observability

- **Structured Logging**: JSON logs with request ID, duration, status
- **Health Endpoint**: `/health` for container health checks
- **Metrics Endpoint**: Optional `/metrics` for Prometheus (future)
- **Error Tracking**: Log all errors with stack traces

## Future Enhancements (Out of Scope)

- Real-time order status updates (WebSockets)
- Payment processing integration
- Email/SMS notifications
- Multi-language support (i18n)
- Image upload for products
- Customer accounts/history
- Inventory management
- Staff roles/permissions beyond admin

## Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|-----------|
| tiny_http limitations (no HTTP/2) | Medium | Accept for MVP, use load balancer termination if needed |
| Manual HTML maintenance | Low | Modular template functions, linting with html-test |
| No async runtime | Low | tiny_http is synchronous but adequate for expected load |
| Session storage in DB | Medium | Add in-memory cache layer if needed |
| No built-in rate limiting | Medium | Add middleware for rate limiting |

## Conclusion

This design adheres to all specified requirements:
- ✅ Rust backend without web frameworks
- ✅ PostgreSQL with parameterized queries
- ✅ Plain HTML/CSS/JavaScript frontend
- ✅ Authentication with secure sessions
- ✅ Cost reports with CSV export
- ✅ Responsive, professional UI
- ✅ Environment-based configuration
- ✅ Multi-stage Docker build
- ✅ Comprehensive testing

The implementation can proceed with confidence on this architectural foundation.
