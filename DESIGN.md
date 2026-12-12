# Tapeo - Technical Design Document

## Overview

Tapeo is a web application for a take-away food company with two distinct areas:
- **Public Area**: No authentication required; customers browse menu, build cart, and place orders
- **Private Area**: Staff-only; requires authentication, provides cost reports and order management

This document describes the architecture, components, and implementation decisions for the application.

---

## Technology Stack

### Backend (Rust)

| Component | Choice | Version | Rationale |
|-----------|--------|---------|-----------|
| HTTP Server | `tiny_http` | 0.12 | Zero-abstraction HTTP server, no framework semantics, raw request/response handling |
| Database | `postgres` + `r2d2_postgres` | 0.19 + 0.18 | Mature PostgreSQL driver with connection pooling |
| Async Postgres | `tokio-postgres` | 0.7 | Required by r2d2_postgres for connection management |
| Migration | Custom inline SQL | - | Versioned SQL applied on startup with checksums, no external migration tool |
| Password Hashing | `argon2` | 0.5 | Modern memory-hard KDF, OWASP recommended |
| Serialization | `serde` + `serde_json` | 1.0 | Standard Rust serialization with derive macros |
| Logging | `tracing` + `tracing-subscriber` | 0.1 + 0.3 | Structured, contextual logging with environment filter |
| Date/Time | `chrono` | 0.4 | Timezone-aware datetime, serde support |
| Random/Secrets | `rand` | 0.8 | Cryptographically secure random number generation |
| Hashing | `sha2` | 0.10 | SHA-256 for migration checksums |
| Encoding | `base64` | 0.21 | Session secret encoding, cookie values |
| Error Handling | `thiserror` | 1.0 | Ergonomic custom error types |
| Decimals | `rust_decimal` | 1.33 | Exact decimal arithmetic for money calculations |
| Text Processing | `regex` | 1.0 | Input validation patterns |
| Singleton | `once_cell` | 1.19 | Lazy initialization where needed |

### Frontend

| Component | Choice | Rationale |
|-----------|--------|-----------|
| HTML | Plain HTML5 | No templating engine, rendered as strings from Rust handlers |
| CSS | Plain CSS3 | Mobile-first responsive design, CSS Grid/Flexbox |
| JavaScript | ES6+ | LocalStorage for cart, fetch API for AJAX, no frameworks |
| Icons | None (text-based) | No external CDN dependencies per requirements |
| CSRF Protection | Hidden form fields | Token in forms validated server-side |

### Database (PostgreSQL)

| Component | Choice | Rationale |
|-----------|--------|-----------|
| Database | PostgreSQL 16 | JSONB support, window functions, mature ecosystem |
| Connection Pooling | r2d2 | Thread-safe connection pooling (10 connections max) |
| Migrations | Versioned SQL files | Applied on startup, checksums verify integrity |
| Decimal Type | `NUMERIC(10,2)` | Exact money representation |

---

## Project Structure

```
tapeo/
├── Cargo.toml                    # Dependencies and project metadata
├── Dockerfile                    # Multi-stage build (builder + production)
├── docker-compose.yml            # App + PostgreSQL services for local dev
├── .env.example                  # Environment variable template
├── .gitignore                    # Git ignore rules (target/, .env, etc.)
├── README.md                     # Setup and usage instructions
├── DESIGN.md                     # This technical design document
├── migrations/                   # SQL migrations (versioned)
│   ├── 001_create_schema.sql     # Tables, indexes, initial admin user
│   └── 002_seed_menu.sql         # Sample categories and products
├── static/                       # Frontend assets
│   ├── css/
│   │   └── style.css             # Responsive stylesheet (mobile-first)
│   └── js/
│       ├── cart.js               # Cart management, localStorage, checkout
│       └── admin.js              # Admin panel interactivity, AJAX
└── src/
    ├── main.rs                   # Entry point, config loading, logging setup
    ├── config.rs                 # Environment variable parsing and validation
    ├── context.rs                # AppState struct (db_pool, config, secrets)
    ├── database.rs               # Connection pool setup, migrations, seeding
    ├── error.rs                  # AppError enum, error conversions
    ├── models/                   # Data models and business logic
    │   ├── mod.rs                # Module exports
    │   ├── user.rs               # User struct, password hashing
    │   ├── product.rs            # Product, Category structs
    │   ├── order.rs              # Order, OrderItem, OrderStatus enum
    │   └── report.rs             # Report structures (by_day, by_product, by_category)
    ├── handlers/                 # HTTP request handlers
    │   ├── mod.rs                # Module exports
    │   ├── server.rs             # tiny_http server, routing, 404 handler
    │   ├── public.rs             # Public area: menu, cart, checkout, orders
    │   ├── private.rs            # Private area: login, orders, reports
    │   └── static_files.rs       # Static file serving with MIME types
    ├── middleware/               # Request interceptors
    │   ├── mod.rs                # Module exports
    │   ├── auth.rs               # Session validation, login/logout logic
    │   └── csrf.rs               # CSRF token generation and validation
    └── utils/                    # Utility functions
        ├── mod.rs                # Module exports
        ├── html_escape.rs        # XSS prevention (html_escape function)
        ├── session.rs            # Session cookie generation/parsing
        └── validation.rs         # Input validation (phone, time, quantities)
```

---

## Architecture

### High-Level Architecture

```
┌──────────────────────────────────────────────────────────────────────┐
│                              Client                                   │
│                    (Browser: Chrome, Firefox, Safari)                 │
└──────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌──────────────────────────────────────────────────────────────────────┐
│                     tiny_http Server (port 8080)                      │
│                  (Rust, single-threaded request loop)                 │
└──────────────────────────────────────────────────────────────────────┘
                                  │
                    ┌─────────────┼─────────────┐
                    │             │             │
                    ▼             ▼             ▼
┌──────────────┐  ┌──────────────┐  ┌──────────────────────┐
│ Public       │  │ Private      │  │ Static Files         │
│ Handlers     │  │ Handlers     │  │ (/static/*)          │
│ - No auth    │  │ - Auth mwl   │  │ - CSS, JS            │
│ - Cart       │  │ - CSRF check │  └──────────────────────┘
└──────────────┘  └──────┬───────┘
                         │
                         ▼
               ┌──────────────────────┐
               │  Database Handler    │
               │  r2d2 connection     │
               │  pool (max 10)       │
               └──────────┬───────────┘
                          │
                          ▼
               ┌──────────────────────┐
               │   PostgreSQL 16      │
               │   (persistent data)   │
               └──────────────────────┘
```

### Request Flow

#### Public Area Request

```
GET /menu
  ↓
tiny_http receives request
  ↓
Router: matches (GET, "/menu")
  ↓
handlers::public::menu()
  ↓
db_pool.get() → execute query: SELECT categories, products
  ↓
Build HTML response (inline string)
  ↓
Response: 200 OK, text/html
```

#### Private Area Request (authenticated)

```
POST /admin/orders/42/status
  ↓
tiny_http receives request
  ↓
Router: matches (POST, "/admin/orders/*")
  ↓
middleware::auth::check_session()
  ├─ Parse Cookie: session_id
  ├─ Verify HMAC signature with SESSION_SECRET
  └─ Lookup in sessions table (check expires_at)
  ↓
middleware::csrf::validate_token()
  ├─ Parse form: csrf_token
  └─ Compare with session token
  ↓
handlers::private::update_order_status()
  ↓
Validate status transition
  ↓
db_pool.get() → UPDATE orders SET status = ... WHERE id = $1
  ↓
Response: 302 Redirect to /admin/orders
```

#### Order Creation Flow

```
POST /order
  ↓
Parse form data: customer_name, phone, pickup_time, notes, cart_items
  ↓
Validation:
  - Name/phone not empty
  - Phone format (regex)
  - Pickup time in future (&lt; 24h)
  - Each product exists and available
  - Quantities > 0
  ↓
BEGIN transaction
  ↓
Insert into orders (generate order_number: ORD-XXXXXX)
  ↓
Insert into order_items (snapshot: product_name, price, cost)
  ↓
COMMIT
  ↓
Response: 302 Redirect to /order/{order_number}
```

---

## Database Schema

### Tables

```sql
-- Schema version tracking
CREATE TABLE schema_version (
    version INTEGER PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    applied_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    checksum VARCHAR(64) NOT NULL
);

-- Staff users (authenticated)
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    username VARCHAR(50) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,  -- argon2id hash
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    last_login TIMESTAMP WITH TIME ZONE
);

-- Product categories
CREATE TABLE categories (
    id SERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    description TEXT,
    display_order INTEGER DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Products (menu items)
CREATE TABLE products (
    id SERIAL PRIMARY KEY,
    category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    name VARCHAR(200) NOT NULL,
    description TEXT,
    unit_cost DECIMAL(10, 2) NOT NULL DEFAULT 0.00,   -- for margin calc
    sale_price DECIMAL(10, 2) NOT NULL DEFAULT 0.00,  -- customer price
    available BOOLEAN DEFAULT TRUE,
    display_order INTEGER DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    CHECK (unit_cost >= 0),
    CHECK (sale_price >= 0)
);

-- Orders (customer orders)
CREATE TABLE orders (
    id BIGSERIAL PRIMARY KEY,
    order_number VARCHAR(20) UNIQUE NOT NULL,  -- e.g., "ORD-000123"
    customer_name VARCHAR(100) NOT NULL,
    customer_phone VARCHAR(20) NOT NULL,
    pickup_time TIMESTAMP WITH TIME ZONE NOT NULL,
    notes TEXT,
    status VARCHAR(20) DEFAULT 'received' CHECK (
        status IN ('received', 'preparing', 'ready', 'delivered', 'cancelled')
    ),
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Order items (snapshot at order time)
CREATE TABLE order_items (
    id SERIAL PRIMARY KEY,
    order_id BIGINT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES products(id),
    product_name VARCHAR(200) NOT NULL,  -- snapshot
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_price DECIMAL(10, 2) NOT NULL,  -- sale_price at order time
    cost_at_order DECIMAL(10, 2) NOT NULL  -- unit_cost at order time
);

-- Active sessions (for logout and expiry)
CREATE TABLE sessions (
    id VARCHAR(64) PRIMARY KEY,         -- session token (hex)
    user_id INTEGER REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMP WITH TIME ZONE NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Cart items (session-based, guest users)
CREATE TABLE cart_items (
    id SERIAL PRIMARY KEY,
    session_id VARCHAR(64) NOT NULL,
    product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    UNIQUE(session_id, product_id)
);
```

### Indexes

```sql
CREATE INDEX idx_products_category ON products(category_id);
CREATE INDEX idx_products_available ON products(available);
CREATE INDEX idx_products_name ON products(name);
CREATE INDEX idx_orders_status ON orders(status);
CREATE INDEX idx_orders_created ON orders(created_at);
CREATE INDEX idx_orders_pickup ON orders(pickup_time);
CREATE INDEX idx_orders_number ON orders(order_number);
CREATE INDEX idx_order_items_order ON order_items(order_id);
CREATE INDEX idx_cart_items_session ON cart_items(session_id);
CREATE INDEX idx_sessions_user ON sessions(user_id);
CREATE INDEX idx_sessions_expires ON sessions(expires_at);
```

---

## Key Components

### 1. Application Context (AppState)

```rust
pub struct AppState {
    pub db_pool: Pool<PostgresConnectionManager<NoTls>>,
    pub config: Config,
    pub(super) session_secret: [u8; 32],
}
```

Shared across all request handlers via `Arc<AppState>`. Cloned cheaply per request.

### 2. Configuration

Loaded from environment variables (all required except `BIND_ADDRESS` and `RUST_LOG`):

| Variable | Type | Required | Description |
|----------|------|----------|-------------|
| `DATABASE_URL` | String | Yes | PostgreSQL connection string |
| `BIND_ADDRESS` | String | No | Listen address (default: `0.0.0.0:8080`) |
| `ADMIN_USERNAME` | String | Yes | Initial admin username (seeded if not exists) |
| `ADMIN_PASSWORD` | String | Yes | Initial admin password (seeded if not exists) |
| `SESSION_SECRET` | Base64 | Yes | 32-byte secret for HMAC signing cookies |
| `RUST_LOG` | String | No | Tracing filter (default: `info`) |

### 3. Authentication Flow

#### Login

1. User submits `POST /admin/login` with username/password
2. Handler queries `users` table by username
3. Verify password with `argon2::verify_encoded()`
4. Generate random session token (32 bytes hex-encoded = 64 chars)
5. Calculate HMAC-SHA256 of token with SESSION_SECRET
6. Insert into `sessions` with `expires_at = now() + 24h`
7. Set cookie: `session_id=<token>; HttpOnly; Secure; SameSite=Strict; Path=/admin`
8. Redirect to `/admin`

#### Session Validation (middleware)

1. Parse `Cookie` header for `session_id`
2. Verify HMAC signature matches
3. Query `sessions` table by token
4. Check `expires_at > now()`
5. If valid, attach `user_id` to request context
6. If invalid/expired, return `401 Unauthorized` or redirect to `/admin/login`

#### Logout

1. User submits `POST /admin/logout` (CSRF-protected)
2. Delete session from `sessions` table
3. Clear cookie: `Set-Cookie: session_id=; Max-Age=0`
4. Redirect to `/admin/login`

### 4. CSRF Protection

Only applied to POST requests in private area (`/admin/*`):

1. **Token generation**: On page load (GET handler), generate random 32-byte token, store in session
2. **Token embedding**: Add `<input type="hidden" name="csrf_token" value="<token>">` to forms
3. **Token validation**: On POST, compare submitted token with session token
4. **Invalid token**: Return `403 Forbidden`

### 5. Public Area Handlers

| Route | Method | Handler | Description |
|-------|--------|---------|-------------|
| `/` | GET | `public::index` | Redirect to `/menu` |
| `/menu` | GET | `public::menu` | List categories and products |
| `/cart` | GET | `public::cart` | Display cart (reads from cookie/session) |
| `/checkout` | GET | `public::checkout` | Checkout form with customer details |
| `/order` | POST | `public::create_order` | Validate and create order |
| `/order/{number}` | GET | `public::order_confirmation` | Display order confirmation |

### 6. Private Area Handlers

| Route | Method | Handler | Description |
|-------|--------|---------|-------------|
| `/admin` | GET | `private::admin_dashboard` | Dashboard with stats |
| `/admin/login` | GET | `private::login_page` | Login form |
| `/admin/login` | POST | `private::login` | Process login |
| `/admin/logout` | POST | `private::logout` | Process logout |
| `/admin/orders` | GET | `private::orders_list` | List orders with filters |
| `/admin/orders/{id}` | GET | `private::order_detail` | Order details |
| `/admin/orders/{id}/status` | POST | `private::update_order_status` | Update status |
| `/admin/reports` | GET | `private::reports` | Report form (date range) |
| `/admin/reports` | POST | `private::reports_post` | Generate report |
| `/admin/reports/{type}.csv` | GET | `private::report_download` | Download CSV |

Report types:
- `by_day` - Totals per day
- `by_product` - Sales per product
- `by_category` - Sales per category

### 7. Report Queries

#### By Day

```sql
SELECT
    DATE(o.created_at) as day,
    SUM(oi.cost_at_order * oi.quantity) as total_cost,
    SUM(oi.unit_price * oi.quantity) as total_revenue,
    SUM((oi.unit_price - oi.cost_at_order) * oi.quantity) as margin
FROM orders o
JOIN order_items oi ON o.id = oi.order_id
WHERE o.created_at >= $1 AND o.created_at <= $2
  AND o.status != 'cancelled'
GROUP BY DATE(o.created_at)
ORDER BY day;
```

#### By Product

```sql
SELECT
    p.name as product,
    c.name as category,
    SUM(oi.quantity) as units_sold,
    SUM(oi.cost_at_order * oi.quantity) as total_cost,
    SUM(oi.unit_price * oi.quantity) as total_revenue,
    SUM((oi.unit_price - oi.cost_at_order) * oi.quantity) as margin
FROM products p
JOIN categories c ON p.category_id = c.id
JOIN order_items oi ON p.id = oi.product_id
JOIN orders o ON oi.order_id = o.id
WHERE o.created_at >= $1 AND o.created_at <= $2
  AND o.status != 'cancelled'
GROUP BY p.id, c.id
ORDER BY margin DESC;
```

### 8. Security Measures

| Threat | Mitigation |
|--------|------------|
| SQL Injection | Parameterized queries only (`$1`, `$2` placeholders) |
| XSS (output) | `html_escape()` for all user input in HTML |
| XSS (input) | `textContent` in JavaScript (not `innerHTML`) |
| CSRF | Token validation on all private POST requests |
| Session Hijacking | HttpOnly, Secure, SameSite=Strict cookies |
| Brute Force | Argon2id password hashing (memory-hard) |
| Command Injection | No shell execution with user input |
| Path Traversal | Whitelist `/static/` prefix, no user input in paths |

### 9. Testing Strategy

#### Unit Tests

```rust
// config.rs - validate environment parsing
#[test]
fn test_missing_database_url() { ... }
#[test]
fn test_valid_config() { ... }

// order.rs - business logic
#[test]
fn test_status_transitions() { ... }
#[test]
fn test_order_item_calculations() { ... }

// html_escape.rs - XSS prevention
#[test]
fn test_escape_special_chars() { ... }
```

#### Integration Tests

```rust
// Requires PostgreSQL with TEST_DATABASE_URL
#[test]
fn test_full_order_flow() { ... }
#[test]
fn test_login_logout() { ... }
#[test]
fn test_report_generation() { ... }
```

Run with:
```bash
# Unit tests only
cargo test

# All tests (including integration)
DATABASE_URL=postgres://localhost/test_db cargo test --all
```

### 10. Docker Configuration

#### Multi-Stage Build

**Builder stage:**
1. Use `rust:1.75-slim-bookworm` as base
2. Install `pkg-config`, `libssl-dev`
3. Copy manifests, build dummy binary (cache layer)
4. Copy full source, build release binary

#### Production stage:

```dockerfile
FROM debian:bookworm-slim
# Install only ca-certificates and curl (for healthcheck)
# Create non-root user (UID 1000)
# Copy binary from builder
# Copy static files and migrations
# Run as non-root
# Health check endpoint
```

#### docker-compose.yml

Services:
- `tapeo` - Application container
- `postgres` - PostgreSQL 16-alpine

Configuration via environment variables from `.env` file.

---

## Implementation Details

### Error Handling

```rust
#[derive(Error, Debug)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] postgres::Error),

    #[error("Connection pool error: {0}")]
    Pool(#[from] r2d2::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Not found: {0}")]
    NotFound(String),
}
```

Errors convert to appropriate HTTP status codes in handlers.

### Logging

Structured logging via `tracing` crate:

```rust
// In handlers
tracing::info!("Processing order for customer: {}", customer_name);
tracing::debug!("Cart items: {:?}", cart_items);
tracing::error!("Database connection failed: {}", e);

// Filter via environment
RUST_LOG=tapeo=debug,hyper=warn cargo run
```

### Decimal Handling

Money values use `rust_decimal::Decimal` for exact arithmetic:

```rust
let price = rust_decimal::Decimal::from_str("7.99").unwrap();
let cost = rust_decimal::Decimal::from_str("3.50").unwrap();
let margin = price - cost;  // Exact: 4.49
```

Database I/O:
- Read: Parse from string (`$1::text`)
- Write: Format as string

---

## Deployment

### Environment-Specific Configuration

| Environment | DATABASE_URL | BIND_ADDRESS | Notes |
|-------------|--------------|--------------|-------|
| Development | `postgres://localhost/tapeo` | `127.0.0.1:8080` | Local PostgreSQL |
| Staging | `postgres://staging-db/tapeo` | `0.0.0.0:8080` | Private network |
| Production | `postgres://prod-db/tapeo` | `0.0.0.0:8080` | Behind reverse proxy, HTTPS |

### Build and Deploy

```bash
# Build container image
docker build -t tapeo:latest .

# Run with docker-compose (local)
cp .env.example .env
# Edit .env with production values
docker compose up -d

# View logs
docker compose logs -f tapeo

# Stop
docker compose down

# Deploy to server
docker save tapeo:latest | ssh server 'docker load'
ssh server 'docker compose up -d'
```

### Health Check

Endpoint: `GET /health`

Response: `{"status":"ok","service":"tapeo"}`

Used by Docker and container orchestrators for liveness probes.

---

## Migration Strategy

### Versioning

Migrations are numbered files: `NNN_description.sql`

### Running on Startup

1. Check if `schema_version` table exists
2. Read all migration files from `migrations/` directory
3. For each migration with version > current:
   - Calculate SHA-256 checksum
   - Execute SQL in savepoint
   - If successful: record version and checksum
   - If failed: rollback and error
4. Complete transaction

### Manual Migration

For debugging or manual updates:

```bash
psql $DATABASE_URL -f migrations/003_new_feature.sql
psql $DATABASE_URL -c "INSERT INTO schema_version (version, name, checksum) VALUES (3, '003_new_feature.sql', 'checksum')"
```

---

## Future Considerations

### Potential Enhancements

1. **Payment Integration**: Stripe/PayPal for online payments
2. **Email Notifications**: Order confirmation, status updates
3. **Menu Management API**: Staff can modify menu via admin UI
4. **Real-time Orders**: WebSocket for live order updates in kitchen
5. **Analytics Dashboard**: Sales trends, popular items
6. **Multi-restaurant Support**: Single deployment for multiple locations

### Technical Debt

- Consider moving to async I/O (tokio) for better concurrency
- Add database read replica for read-heavy workloads
- Implement caching for menu data (Redis)
- Add metrics export (Prometheus)

---

## Glossary

- **Order Number**: Human-readable identifier, format `ORD-XXXXXX`
- **Status**: Current state in order lifecycle (received → preparing → ready → delivered)
- **Unit Cost**: Internal cost to produce one unit (staff only visible)
- **Sale Price**: Customer-facing price
- **Margin**: Sale price - Unit cost
- **Session**: Temporary authentication token stored in database

---

## License

MIT License - see LICENSE file for details.

---

*This document was generated from the implementation and represents the current state of the Tapeo application.*
