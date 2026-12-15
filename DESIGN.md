# Tapeo - Technical Design Document

## Overview

Tapeo is a take-away food ordering web application with a public customer-facing area and a private staff dashboard for cost reporting. The application is built with Rust (no web frameworks), plain HTML/CSS/JavaScript, and PostgreSQL.

## Technology Stack

### Backend
| Component | Choice | Rationale |
|-----------|--------|-----------|
| HTTP Server | `tiny_http` | Zero-framework requirement; simple, blocking I/O server that works reliably with standard library |
| JSON | `serde` + `serde_json` | Standard serialization/deserialization |
| Database | `tokio-postgres` + `postgres` | PostgreSQL driver with connection pooling support |
| Password Hashing | `argon2` | Modern, memory-hard algorithm (preferred over bcrypt) |
| Session Management | Custom with `rand` + `base64` | Secure random session tokens, HttpOnly cookies |
| HTTP Utilities | `time` | Date/time handling for expiration, validation |

**Note:** We use `tiny_http` for the blocking server and spawn async tasks via `std::thread` for each request. Inside those threads we can use `tokio` runtime for database access. This respects the "no block_on inside async" rule because we spawn a fresh runtime per request.

### Frontend
| Component | Choice | Rationale |
|-----------|--------|-----------|
| Templates | Server-side HTML with `askama` (optional) or plain writes | Avoids framework; templates in files not strings |
| Styling | Vanilla CSS with CSS Custom Properties | Design system, dark mode, responsive |
| Interactivity | Vanilla JavaScript (ES6 modules) | No bundlers, no frameworks |
| State | localStorage for cart | Persistent across sessions |
| Data Fetching | `fetch()` API | Modern浏览器标准 |

### Database
| Component | Choice |
|-----------|--------|
| Database | PostgreSQL 15+ |
| Migrations | SQL files in `migrations/` directory, applied in version order on startup |
| Connection Pooling | `deadpool-postgres` or `bb8-postgres` |

### Testing
| Component | Choice |
|-----------|--------|
| Unit Tests | Rust's built-in `#[test]` with `tokio-test` |
| Integration Tests | Separate binary in `tests/` using `reqwest` + test PostgreSQL |
| Visual Tests | Shell scripts with `curl` checking HTML structure, CSS class presence |
| Screenshot Tests | Optional: Puppeteer or Playwright when available |

### DevOps
| Component | Choice |
|-----------|--------|
| Containerization | Docker multi-stage build |
| Orchestration (dev) | docker-compose.yml with PostgreSQL service |
| Environment | `.env` file (excluded from repo), `.env.example` committed |

## Project Structure

```
tapeo/
├── Cargo.toml                    # Dependencies and workspace config
├── Cargo.lock
├── README.md                     # Setup, deployment, usage instructions
├── DESIGN.md                     # This document
├── .env.example                  # Template for environment variables
├── .dockerignore
├── Dockerfile                    # Multi-stage production build
├── docker-compose.yml            # Local dev with PostgreSQL
├── migrations/
│   ├── 001_create_schema.sql     # Tables, indexes, constraints
│   ├── 002_seed_menu.sql         # Sample categories, products, admin user
│   └── 003_add_status_tracking.sql # Additional schema updates
├── src/
│   ├── main.rs                   # Entry point, server startup, migrations
│   ├── config.rs                 # Environment variable parsing
│   ├── errors.rs                 # Custom error types (Result aliases)
│   ├── app.rs                    # Application initialization (DB pool, router)
│   │
│   ├── http/
│   │   ├── mod.rs                # HTTP server setup
│   │   ├── router.rs             # URL routing (no framework)
│   │   ├── middleware.rs         # Auth middleware, CSRF, session handling
│   │   ├── handlers/
│   │   │   ├── mod.rs
│   │   │   ├── public.rs         # Menu, cart, checkout handlers
│   │   │   ├── auth.rs           # Login, logout, session handlers
│   │   │   └── admin.rs          # Dashboard, reports, orders handlers
│   │   └── responses.rs          # JSON/HTML response builders
│   │
│   ├── db/
│   │   ├── mod.rs                # Connection pool, migrations runner
│   │   ├── pool.rs               # Postgres connection pool
│   │   ├── queries.rs            # SQL query functions (no raw SQL in handlers)
│   │   └── models.rs             # Data structs for DB round-trips
│   │
│   ├── templates/
│   │   ├── layout.html           # Base layout with header/footer
│   │   ├── public/
│   │   │   ├── home.html         # Landing page
│   │   │   ├── menu.html         # Menu page with search/filter
│   │   │   ├── cart.html         # Cart page
│   │   │   ├── checkout.html     # Checkout form
│   │   │   └── confirmation.html # Order confirmation
│   │   └── admin/
│   │       ├── layout.html       # Admin base layout (sidebar)
│   │       ├── login.html        # Login page
│   │       ├── dashboard.html    # Admin dashboard
│   │       ├── orders.html       # Orders list with status management
│   │       └── reports.html      # Cost reports page
│   │
│   ├── static/
│   │   ├── css/
│   │   │   ├── base.css          # Reset, CSS custom properties, typography
│   │   │   ├── layout.css        # Grid/flex containers, responsive utilities
│   │   │   ├── public.css        # Public area component styles
│   │   │   └── admin.css         # Admin area component styles
│   │   ├── js/
│   │   │   ├── cart.js           # Cart logic, localStorage, quantity controls
│   │   │   ├── menu.js           # Product filtering, search, add-to-cart
│   │   │   ├── checkout.js       # Form validation, time slot picker
│   │   │   └── admin.js          # Dashboard charts, report filters, CSV export
│   │   └── images/
│   │       ├── logo.svg          # Brand logo (inline in templates)
│   │       └── placeholders/     # SVG placeholders for products
│   │
│   └── utils/
│       ├── crypto.rs             # Session token generation, CSRF
│       ├── html.rs               # HTML escaping utilities (XSS prevention)
│       └── validators.rs         # Phone, name, date validation
│
├── tests/
│   ├── integration/
│   │   ├── mod.rs                # Test setup (test server, test DB)
│   │   ├── test_menu.rs          # Menu listing, availability, prices
│   │   ├── test_order.rs         # Order flow, validation errors, confirmation
│   │   ├── test_auth.rs          # Login/logout, protected routes
│   │   ├── test_reports.rs       # Cost reports, CSV export, calculations
│   │   ├── test_orders_admin.rs  # Orders list, status changes
│   │   ├── test_security.rs      # CSRF, XSS escaping, SQL injection protection
│   │   └── test_look_and_feel.rs # HTML structure, asset loading, class presence
│   │
│   ├── smoke/
│   │   └── smoke_test.sh         # End-to-end shell smoke tests
│   │
│   └── fixtures/
│       └── test_data.sql         # Test data setup/reset scripts
│
└── scripts/
    ├── smoke-test.sh             # Public smoke test wrapper
    └── setup-dev.sh              # Optional dev setup helper
```

## Database Schema

### Core Tables

```sql
-- Categories: "Burgers", "Pizza", "Sides", "Drinks", "Desserts"
CREATE TABLE categories (
    id SERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL UNIQUE,
    description TEXT,
    display_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Products (menu items)
CREATE TABLE products (
    id SERIAL PRIMARY KEY,
    category_id INT NOT NULL REFERENCES categories(id) ON DELETE RESTRICT,
    name VARCHAR(200) NOT NULL,
    description TEXT NOT NULL,
    unit_cost DECIMAL(10, 2) NOT NULL CHECK (unit_cost >= 0),
    sale_price DECIMAL(10, 2) NOT NULL CHECK (sale_price > 0),
    available BOOLEAN NOT NULL DEFAULT true,
    display_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Ingredients/Ingredients categories for cost breakdown
CREATE TABLE ingredient_categories (
    id SERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL UNIQUE
);

-- Track ingredient costs per product (for margin calculation)
CREATE TABLE product_ingredients (
    product_id INT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    ingredient_category INT NOT NULL REFERENCES ingredient_categories(id),
    cost DECIMAL(10, 2) NOT NULL,
    PRIMARY KEY (product_id, ingredient_category)
);

-- Customers (optional table; can also just store in orders)
CREATE TABLE customers (
    id SERIAL PRIMARY KEY,
    name VARCHAR(200) NOT NULL,
    phone VARCHAR(20) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Orders
CREATE TABLE orders (
    id SERIAL PRIMARY KEY,
    order_number VARCHAR(20) NOT NULL UNIQUE,
    customer_id INT REFERENCES customers(id),
    customer_name VARCHAR(200) NOT NULL,
    customer_phone VARCHAR(20) NOT NULL,
    pickup_time TIMESTAMPTZ NOT NULL CHECK (pickup_time > NOW()),
    notes TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'received' 
        CHECK (status IN ('received', 'preparing', 'ready', 'delivered', 'cancelled')),
    total_cost DECIMAL(10, 2) NOT NULL,
    total_revenue DECIMAL(10, 2) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Order items (line items)
CREATE TABLE order_items (
    id SERIAL PRIMARY KEY,
    order_id INT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    product_id INT NOT NULL REFERENCES products(id),
    quantity INT NOT NULL CHECK (quantity > 0),
    unit_cost DECIMAL(10, 2) NOT NULL,
    unit_price DECIMAL(10, 2) NOT NULL,
    subtotal_cost DECIMAL(10, 2) NOT NULL,
    subtotal_revenue DECIMAL(10, 2) NOT NULL
);

-- Staff users
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    username VARCHAR(100) NOT NULL UNIQUE,
    password_hash VARCHAR(255) NOT NULL,
    role VARCHAR(20) NOT NULL DEFAULT 'staff' CHECK (role IN ('admin', 'staff')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Sessions (for token-based auth + HttpOnly cookies)
CREATE TABLE sessions (
    token VARCHAR(64) PRIMARY KEY,
    user_id INT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL
);

-- Indexes
CREATE INDEX idx_products_category ON products(category_id);
CREATE INDEX idx_products_available ON products(available);
CREATE INDEX idx_orders_status ON orders(status);
CREATE INDEX idx_orders_pickup_time ON orders(pickup_time);
CREATE INDEX idx_orders_created_at ON orders(created_at);
CREATE INDEX idx_orders_customer_phone ON orders(customer_phone);
```

## API Design

### Public Endpoints (no authentication required)

| Method | Path | Description |
|--------|------|-------------|
| GET | `/` | Home page (landing) |
| GET | `/menu` | Menu page (all products, with search/filter) |
| GET | `/api/menu` | JSON menu data (grouped by category) |
| GET | `/api/products/{id}` | Single product JSON |
| POST | `/api/orders` | Place new order (JSON body) |
| GET | `/order/{number}` | Order confirmation page |

### Private Endpoints (require session authentication)

| Method | Path | Description |
|--------|------|-------------|
| GET | `/admin` | Admin menu/dashboard |
| GET | `/admin/login` | Login page |
| POST | `/admin/login` | Login submission (form) |
| POST | `/admin/logout` | Logout (form) |
| GET | `/admin/dashboard` | Dashboard with KPIs |
| GET | `/admin/orders` | Orders list |
| PUT | `/admin/orders/{id}/status` | Update order status |
| GET | `/admin/reports` | Cost reports page |
| GET | `/api/reports/cost` | JSON cost report (date range) |
| GET | `/api/reports/cost.csv` | CSV export of cost report |
| GET | `/api/reports/by-day` | Breakdown by day |
| GET | `/api/reports/by-product` | Breakdown by product |
| GET | `/api/reports/by-category` | Breakdown by ingredient category |

### Health Check

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Health check for Docker/container orchestration |

## HTTP Server Architecture

Since we cannot use web frameworks, we implement a minimal HTTP layer:

```
┌─────────────────────────────────────────────────────────┐
│                    tiny_http server                      │
│              (listening on PORT from env)                │
└─────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────┐
│                    Router                                │
│  Route based on path + method → handler function         │
│  Example: GET /api/menu → handlers::public::get_menu    │
└─────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────┐
│                  Middleware Stack                        │
│  - Session cookie extraction & validation               │
│  - CSRF token verification (POST/PUT only)              │
│  - Auth requirement check (admin routes)                │
│  - Logging                                              │
└─────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────┐
│                    Handler                               │
│  - Extract query/body parameters                        │
│  - Validate input                                       │
│  - Call DB layer                                        │
│  - Return (Response or Error)                           │
└─────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────┐
│                   Database Pool                          │
│         (deadpool-postgres connection pool)              │
└─────────────────────────────────────────────────────────┘
```

## Session & Authentication Design

1. **Password Storage**: Argon2id with params `m=65536, t=3, p=4` (OWASP recommendations)
2. **Session Tokens**: 32-byte cryptographically random tokens, base64-encoded (43 chars)
3. **Cookie**: `Set-Cookie: session=<token>; HttpOnly; Secure; SameSite=Lax; Path=/`
4. **Session Expiry**: 24 hours, with automatic cleanup of expired sessions
5. **CSRF Protection**: 
   - Generate CSRF token on login, store in session
   - Require `X-CSRF-Token` header (AJAX) or `_csrf` form field for state-changing requests
   - Compare submitted token against session token

## Error Handling

```rust
// errors.rs - Error enum for application
pub enum AppError {
    BadRequest(String),
    NotFound(String),
    Unauthorized,
    Forbidden,
    ValidationError(Vec<String>),
    DatabaseError(postgres::Error),
    InternalError(String),
}

// Implement Into<Response> to convert errors to appropriate HTTP responses
// - 400 for BadRequest
// - 401 for Unauthorized
// - 403 for Forbidden
// - 404 for NotFound
// - 422 for ValidationError
// - 500 for DatabaseError/InternalError
```

All handlers return `Result<Response, AppError>`, never panic.

## CSS Design System

### Custom Properties (`:root`)

```css
:root {
    /* Colors - warm food palette */
    --color-brand: #e4572e;         /* Tomato red/paprika */
    --color-brand-hover: #c9451d;
    --color-secondary: #1a3628;     /* Deep green/charcoal */
    --color-background: #fff8f0;    /* Cream */
    --color-surface: #ffffff;
    --color-text: #1d1d1d;
    --color-text-muted: #6b6b6b;
    --color-success: #2d6a4f;
    --color-warning: #d97706;
    --color-error: #dc2626;
    
    /* Typography */
    --font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
    --font-size-sm: 0.875rem;
    --font-size-base: 1rem;
    --font-size-lg: 1.125rem;
    --font-size-xl: 1.25rem;
    --font-size-2xl: 1.5rem;
    --font-size-3xl: 2rem;
    --font-size-4xl: 2.5rem;
    --font-weight-bold: 700;
    --font-weight-semi: 600;
    
    /* Spacing - 8px scale */
    --space-1: 0.25rem;   /* 4px */
    --space-2: 0.5rem;    /* 8px */
    --space-3: 0.75rem;   /* 12px */
    --space-4: 1rem;      /* 16px */
    --space-5: 1.25rem;   /* 20px */
    --space-6: 1.5rem;    /* 24px */
    --space-8: 2rem;      /* 32px */
    --space-10: 2.5rem;   /* 40px */
    --space-12: 3rem;     /* 48px */
    --space-16: 4rem;     /* 64px */
    
    /* Layout */
    --max-width: 1120px;
    --border-radius-sm: 8px;
    --border-radius: 12px;
    --border-radius-lg: 16px;
    --border-radius-pill: 999px;
    
    /* Shadows */
    --shadow-sm: 0 1px 2px rgba(0, 0, 0, 0.05);
    --shadow: 0 4px 6px rgba(0, 0, 0, 0.1);
    --shadow-lg: 0 10px 15px rgba(0, 0, 0, 0.1);
    --shadow-xl: 0 20px 25px rgba(0, 0, 0, 0.15);
    
    /* Transitions */
    --transition-fast: 150ms ease;
    --transition: 200ms ease;
    
    /* Z-index */
    --z-sticky: 100;
    --z-drawer: 200;
    --z-modal: 300;
    --z-toast: 400;
}

/* Dark mode */
@media (prefers-color-scheme: dark) {
    :root {
        --color-background: #1a1a1a;
        --color-surface: #2a2a2a;
        --color-text: #f5f5f5;
        --color-text-muted: #b0b0b0;
    }
}

/* Reduced motion */
@media (prefers-reduced-motion: reduce) {
    :root {
        --transition-fast: 0ms;
        --transition: 0ms;
    }
}
```

## Migration Strategy

Migrations are applied automatically on application startup:

1. Read migration files from `migrations/` directory
2. Sort by filename prefix (001_, 002_, etc.)
3. Check `schema_migrations` table for applied migrations
4. Execute pending migrations in order within a transaction
5. Create `schema_migrations` table if it doesn't exist

```rust
// migrations.rs - Migration runner
pub fn run_migrations(pool: &Pool) -> Result<(), MigrationError> {
    let client = pool.get().await?;
    
    // Create schema_migrations table if not exists
    client.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INT PRIMARY KEY)",
        &[],
    )?;
    
    // Read and sort migration files
    let migrations = read_migration_files("migrations/")?;
    
    for migration in migrations {
        let applied: Option<i32> = client.query_one(
            "SELECT version FROM schema_migrations WHERE version = $1",
            &[&migration.version],
        ).await?.get(0);
        
        if applied.is_none() {
            // Execute migration within transaction
            client.transaction(|tx| {
                tx.execute(&migration.sql, &[])?;
                tx.execute(
                    "INSERT INTO schema_migrations (version) VALUES ($1)",
                    &[&migration.version],
                )
            })?;
        }
    }
    
    Ok(())
}
```

## Environment Variables

```env
# Server
PORT=3000
HOST=0.0.0.0

# Database
DATABASE_URL=postgresql://tapeo:tapeo@localhost:5432/tapeo?sslmode=disable

# Session
SESSION_SECRET=your-very-secure-random-string-here  # 32+ random bytes

# Admin (for seeding)
ADMIN_USERNAME=admin
ADMIN_PASSWORD=ChangeMeInDevelopment!2024

# Static file path (for Docker)
STATIC_PATH=/app/static
MIGRATIONS_PATH=/app/migrations
```

## Docker Configuration

### Dockerfile (multi-stage)

```dockerfile
# Builder stage
FROM rust:1.75 as builder
WORKDIR /app
COPY . .
RUN cargo build --release

# Production stage
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
RUN useradd --create-home --shell /bin/bash tapeo

# Copy dependencies first (layer caching)
COPY --from=builder /app/target/release/tapeo /usr/local/bin/
COPY --from=builder /app/migrations /app/migrations
COPY --from=builder /app/static /app/static

USER tapeo
WORKDIR /app

ENV PORT=8080
ENV STATIC_PATH=/app/static
ENV MIGRATIONS_PATH=/app/migrations

EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

CMD ["tapeo"]
```

### docker-compose.yml

```yaml
version: '3.8'

services:
  tapeo:
    build: .
    ports:
      - "3000:8080"
    environment:
      - DATABASE_URL=postgresql://tapeo:tapeo@db:5432/tapeo
      - SESSION_SECRET=dev-development-secret-change-in-production
      - ADMIN_USERNAME=admin
      - ADMIN_PASSWORD=tapeo-admin-2024
      - PORT=8080
    depends_on:
      db:
        condition: service_healthy
    restart: unless-stopped

  db:
    image: postgres:15-alpine
    environment:
      - POSTGRES_USER=tapeo
      - POSTGRES_PASSWORD=tapeo
      - POSTGRES_DB=tapeo
    volumes:
      - tapeo_db:/var/lib/postgresql/data
    ports:
      - "5432:5432"
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U tapeo"]
      interval: 5s
      timeout: 5s
      retries: 5

volumes:
  tapeo_db:
```

## Testing Strategy

### Unit Tests (in `src/`)

- Input validation functions
- Cost calculation logic
- Session token generation
- HTML escaping functions

### Integration Tests (in `tests/`)

Tests run against a real PostgreSQL instance (test database or separate schema).

**Test structure:**
```rust
// tests/integration/test_order.rs
use reqwest::Client;
use crate::integration::setup_test_server;

#[tokio::test]
async fn should_place_valid_order() {
    let (_server, base_url) = setup_test_server().await;
    let client = Client::new();
    
    // Order request
    let response = client.post(format!("{}/api/orders", base_url))
        .json(&serde_json::json!({
            "products": [{"id": 1, "quantity": 2}],
            "customer_name": "John Doe",
            "customer_phone": "+1234567890",
            "pickup_time": "2024-12-15T18:00:00Z"
        }))
        .send()
        .await
        .unwrap();
    
    assert!(response.status().is_success());
    let body = response.json::<serde_json::Value>().await.unwrap();
    assert!(body["order_number"].is_string());
}
```

### Smoke Tests (smoke-test.sh)

```bash
#!/bin/bash
# scripts/smoke-test.sh

set -e

BASE_URL="${Tapeo_BASE_URL:-http://localhost:3000}"

echo "=== Smoke Test Suite ==="

# 1. Menu listing
echo "Testing menu listing..."
curl -sf "$BASE_URL/api/menu" | jq '.' >/dev/null

# 2. Asset loading
echo "Testing assets..."
curl -sf "$BASE_URL/static/css/public.css" -o /dev/null
curl -sf "$BASE_URL/static/js/menu.js" -o /dev/null

# 3. Place order
echo "Testing order placement..."
ORDER_RESPONSE=$(curl -sf -X POST "$BASE_URL/api/orders" -H "Content-Type: application/json" \
    -d '{"products":[{"id":1,"quantity":1}],"customer_name":"Test","customer_phone":"+1234567890","pickup_time":"2099-12-31T23:59:59Z"}')

echo "Order placed: $ORDER_RESPONSE"

# 4. Admin login
echo "Testing admin login..."
SESSION_COOKIE=$(curl -sf -X POST "$BASE_URL/admin/login" \
    -H "Content-Type: application/x-www-form-urlencoded" \
    -d "username=admin&password=tapeo-admin-2024" \
    -c - | grep session | cut -f 7-)

# 5. Verify admin dashboard access
echo "Testing admin dashboard..."
curl -sf -b "session=$SESSION_COOKIE" "$BASE_URL/admin/dashboard" -o /dev/null

# 6. Test report
echo "Testing cost report..."
curl -sf -b "session=$SESSION_COOKIE" "$BASE_URL/api/reports/cost?from=2024-01-01&to=2099-12-31" -o /dev/null

# 7. Test CSV export
echo "Testing CSV export..."
curl -sf -b "session=$SESSION_COOKIE" "$BASE_URL/api/reports/cost.csv?from=2024-01-01&to=2099-12-31" -o /dev/null

# 8. Test anonymous rejection
echo "Testing anonymous rejection..."
if curl -sf "$BASE_URL/admin/dashboard" -o /dev/null; then
    echo "FAIL: Anonymous access to admin should be rejected"
    exit 1
fi

echo "=== All smoke tests passed ==="
```

## Implementation Phases

### Phase 1: Foundation
- Project scaffolding
- Database setup and migrations
- Connection pooling
- Basic HTTP server with routing

### Phase 2: Public API
- Menu listing endpoints
- Order creation with validation
- Order confirmation pages

### Phase 3: Authentication
- User seeding
- Login/logout
- Session management
- Auth middleware

### Phase 4: Admin Features
- Dashboard
- Orders management
- Cost reports
- CSV export

### Phase 5: Frontend Polish
- Responsive layouts
- Cart drawer
- Form validation
- Dark mode support

### Phase 6: Testing
- Unit tests
- Integration tests
- Smoke tests
- Visual look-and-feel tests

### Phase 7: DevOps
- Docker build optimization
- Health checks
- Documentation
- README updates

## Security Considerations

1. **SQL Injection**: All queries use parameterized statements (`?` or `$1` placeholders)
2. **XSS**: User input escaped before HTML output via `html_escape()` function
3. **CSRF**: Tokens required for state-changing operations in admin area
4. **Passwords**: Argon2id hashing with secure parameters
5. **Session Security**: HttpOnly + Secure + SameSite cookies
6. **Input Validation**: Server-side validation for all inputs (name, phone, dates, quantities)
7. **Error Handling**: No stack traces or sensitive data in error responses
8. **Logging**: Structured logs, no secrets or passwords

## Performance Considerations

1. **Connection Pooling**: Reuse database connections
2. **Static Files**: Served as embedded resources or from disk (no recompilation)
3. **Caching**: Menu data cached with short TTL (optional)
4. **Lazy Loading**: Cart drawer loads on demand
5. **Pagination**: Order lists support pagination for large datasets
