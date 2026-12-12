# Tapeo - Technical Design Document

## Overview

Tapeo is a web application for a take-away food company with two distinct areas:
- **Public area**: Customer-facing menu browsing, cart, and ordering (no authentication required)
- **Private area**: Staff-facing reporting and order management (authentication required)

## Technology Stack

### Backend (Rust)

The backend is built with Rust using **only the standard library** and low-level crates:

| Component | Choice | Rationale |
|-----------|--------|-----------|
| **HTTP Server** | `tiny_http` | Lightweight, pure Rust, zero-dep HTTP/1.1 server. Simpler than hyper for our use case, no async complexity. |
| **JSON Serialization** | `serde` + `serde_json` | Industry standard, zero-copy serialization, ergonomic API |
| **PostgreSQL Driver** | `tokio-postgres` + `tokio` | Though we use a blocking server, tokio-postgres provides the best PostgreSQL integration. We'll run it on a dedicated runtime |
| **Password Hashing** | `argon2` | Modern, memory-hard algorithm, more secure than bcrypt |
| **Session Management** | Custom with `rand` + `chrono` | Secure session tokens stored in HttpOnly cookies |
| **Environment Config** | `dotenv` + `std::env` | Development convenience, production uses plain env vars |
| **Logging** | `tracing` + `tracing-subscriber` | Structured, contextual logging with JSON formatter |
| **UUID** | `uuid` | Order numbers and session keys |

> **Note**: We deliberately avoid web frameworks (actix-web, axum, etc.) to meet the explicit requirement. All routing, middleware, and templating are implemented manually.

### Frontend

- **HTML**: Server-rendered templates (string-based with careful escaping)
- **JavaScript**: Plain ES6 modules, no bundlers, no frameworks
- **CSS**: Plain CSS with CSS variables for theming, Flexbox/Grid for layout
- **No CDN dependencies**: All assets served locally

### Database

- **PostgreSQL 15+**
- Parameterized queries only (no string interpolation)
- Versioned migrations run on startup

### Containerization

- **Multi-stage Docker build**: Rust builder stage → slim production image
- **Non-root user**: Security best practice
- **Health check endpoint**: `/health` returning JSON status

## Project Structure

```
tapeo/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── DESIGN.md
├── Dockerfile
├── docker-compose.yml
├── .env.example
├── .gitignore
├── migrations/
│   ├── 001_schema.sql
│   ├── 002_seed_data.sql
│   └── 003_indexes.sql
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── config/
│   │   └── mod.rs
│   ├── db/
│   │   ├── mod.rs
│   │   ├── pool.rs
│   │   └── migrations.rs
│   ├── app/
│   │   ├── mod.rs
│   │   ├── routes/
│   │   │   ├── mod.rs
│   │   │   ├── public.rs
│   │   │   └── private.rs
│   │   ├── handlers/
│   │   │   ├── mod.rs
│   │   │   ├── public_handlers.rs
│   │   │   └── private_handlers.rs
│   │   ├── middleware/
│   │   │   ├── mod.rs
│   │   │   ├── auth.rs
│   │   │   ├── csrf.rs
│   │   │   └── logging.rs
│   │   ├── models/
│   │   │   ├── mod.rs
│   │   │   ├── user.rs
│   │   │   ├── product.rs
│   │   │   ├── order.rs
│   │   │   └── session.rs
│   │   ├── services/
│   │   │   ├── mod.rs
│   │   │   ├── auth.rs
│   │   │   ├── order.rs
│   │   │   └── report.rs
│   │   ├── templates/
│   │   │   ├── mod.rs
│   │   │   ├── html.rs
│   │   │   └── csv.rs
│   │   └── error.rs
│   ├── http/
│   │   ├── mod.rs
│   │   └── server.rs
│   ├── security/
│   │   ├── mod.rs
│   │   ├── hash.rs
│   │   ├── csrf.rs
│   │   └── cookies.rs
│   └── tests/
│       ├── integration/
│       │   ├── mod.rs
│       │   ├── public_api_tests.rs
│       │   ├── private_api_tests.rs
│       │   └── db_tests.rs
│       └── unit/
│           ├── mod.rs
│           ├── security_tests.rs
│           ├── service_tests.rs
│           └── template_tests.rs
└── static/
    ├── css/
    │   ├── main.css
    │   ├── public.css
    │   └── private.css
    ├── js/
    │   ├── app.js
    │   ├── public.js
    │   └── private.js
    └── icons/
        └── favicon.ico
```

## Main Components

### 1. HTTP Server (`src/http/server.rs`)

Custom HTTP/1.1 server using `tiny_http`:

```
┌─────────────────────────────────────────────────┐
│              tiny_http Server                   │
│              (blocking, threaded)               │
└───────────────┬─────────────────────────────────┘
                │
                ▼
┌─────────────────────────────────────────────────┐
│              Request Pipeline                   │
│  ┌─────────┐ ┌─────────┐ ┌─────────┐          │
│  │ Logging │ │  CSRF   │ │  Auth   │          │
│  └─────────┘ └─────────┘ └─────────┘          │
└───────────────┬─────────────────────────────────┘
                │
                ▼
┌─────────────────────────────────────────────────┐
│              Router                             │
│   /public/**  → public_routes                   │
│   /private/** → private_routes (auth required)  │
│   /static/**  → static_file_handler             │
│   /health     → health_check                    │
└───────────────┬─────────────────────────────────┘
                │
                ▼
┌─────────────────────────────────────────────────┐
│              Handlers                           │
│   menu      → list categories & products        │
│   cart      → POST /orders                      │
│   login     → POST /auth/login                  │
│   reports   → GET /reports?from=&to=            │
│   orders    → GET /orders                       │
└─────────────────────────────────────────────────┘
```

### 2. Database Layer (`src/db/`)

#### Connection Pool
- Managed via `deadpool-postgres` for efficient connection reuse
- Configured via `DATABASE_URL` environment variable
- Pool size: 10 connections (configurable)

#### Migrations
Applied on startup in version order:

1. **001_schema.sql**: Core tables (users, categories, products, orders, order_items, sessions)
2. **002_seed_data.sql**: Admin user (from `ADMIN_PASSWORD` env var), sample categories & products
3. **003_indexes.sql**: Performance indexes on frequently queried columns

#### Key Tables

```sql
users
├── id (UUID, PK)
├── username (VARCHAR UNIQUE)
├── password_hash (VARCHAR)
├── created_at (TIMESTAMP)
└── active (BOOLEAN)

categories
├── id (UUID, PK)
├── name (VARCHAR)
├── sort_order (INT)
└── active (BOOLEAN)

products
├── id (UUID, PK)
├── category_id (UUID, FK → categories)
├── name (VARCHAR)
├── description (TEXT)
├── price (DECIMAL(10,2))
├── cost (DECIMAL(10,2))        -- Unit cost for margin calculation
├── available (BOOLEAN)
└── sort_order (INT)

orders
├── id (UUID, PK)
├── order_number (VARCHAR UNIQUE) -- Human-readable format: TPP-YYYYMMDD-XXXX
├── customer_name (VARCHAR)
├── customer_phone (VARCHAR)
├── pickup_time (TIMESTAMP)
├── notes (TEXT)
├── status (VARCHAR)              -- received|preparing|ready|delivered|cancelled
├── created_at (TIMESTAMP)
└── total_revenue (DECIMAL(10,2))

order_items
├── id (UUID, PK)
├── order_id (UUID, FK → orders)
├── product_id (UUID, FK → products)
├── quantity (INT)
├── unit_price (DECIMAL(10,2))    -- Snapshot at order time
└── unit_cost (DECIMAL(10,2))     -- Snapshot at order time

sessions
├── token (VARCHAR, PK)           -- Secure random token
├── user_id (UUID, FK → users)
├── expires_at (TIMESTAMP)
└── created_at (TIMESTAMP)
```

### 3. Authentication & Sessions (`src/security/` + `src/app/middleware/auth.rs`)

#### Password Hashing
- Algorithm: Argon2id
- Parameters: m=65536, t=3, p=4 (OWASP recommendations)
- Hash stored with parameters embedded (argon2 crate format)

#### Session Management
```
Login Flow:
┌─────────────┐     ┌─────────────┐     ┌─────────────┐
│   Client    │────▶│   Server    │────▶│  postgres   │
└─────────────┘     └─────────────┘     └─────────────┘
     │                    │                    │
     │ POST /login        │                    │
     │ (credentials)      │                    │
     ├────────────────────▶                    │
     │                    │ Validate + Hash    │
     │                    │───────────────────▶│
     │                    │                    │
     │                    │◀───────────────────┤
     │                    │   User found       │
     │                    │                    │
     │                    │ Generate token     │
     │                    │ Create session     │
     │                    │───────────────────▶│
     │                    │                    │
     │ 200 OK +           │                    │
     │ HttpOnly cookie    │                    │
     │◀───────────────────┤                    │
     │                    │                    │
```

#### Cookie Security
- `HttpOnly`: Prevent JavaScript access
- `Secure`: HTTPS only (in production)
- `SameSite=Strict`: CSRF protection
- `Path=/private`: Scope to private area

### 4. CSRF Protection (`src/security/csrf.rs`)

Implement double-submit cookie pattern:
1. Server generates CSRF token per session
2. Token stored in cookie (`__csrf`)
3. Token also embedded in forms as hidden field
4. POST requests validated: cookie token === form token

### 5. API Routes

#### Public Routes (no auth)

| Method | Path | Handler | Description |
|--------|------|---------|-------------|
| GET | `/` | `public::index` | Home page |
| GET | `/menu` | `public::menu` | Full menu by category |
| POST | `/orders` | `public::create_order` | Submit order |
| GET | `/orders/{order_number}` | `public::order_status` | Check order status |

#### Private Routes (auth required)

| Method | Path | Handler | Description |
|--------|------|---------|-------------|
| GET | `/login` | `private::login_page` | Login form |
| POST | `/auth/login` | `private::login` | Authenticate |
| POST | `/auth/logout` | `private::logout` | End session |
| GET | `/dashboard` | `private::dashboard` | Overview |
| GET | `/reports` | `private::reports` | Cost report (HTML) |
| GET | `/reports.csv` | `private::reports_csv` | Cost report (CSV) |
| GET | `/orders` | `private::orders_list` | All orders with status |
| POST | `/orders/{id}/status` | `private::update_status` | Update order status |

### 6. Report Generation (`src/app/services/report.rs`)

Cost reports support:
- **Date range filtering**: `?from=2024-01-01&to=2024-01-31`
- **Aggregations**:
  - Total revenue, total cost, total margin
  - Daily breakdown (sum by date)
  - Product breakdown (sum by product with margin %)
  - Category breakdown (sum by category)

```sql
-- Example aggregation query (parameterized)
SELECT 
    DATE(o.created_at) as day,
    SUM(oi.quantity * oi.unit_price) as revenue,
    SUM(oi.quantity * oi.unit_cost) as cost,
    SUM(oi.quantity * (oi.unit_price - oi.unit_cost)) as margin
FROM orders o
JOIN order_items oi ON o.id = oi.order_id
WHERE o.created_at >= $1 AND o.created_at <= $2
  AND o.status != 'cancelled'
GROUP BY DATE(o.created_at)
ORDER BY day;
```

### 7. HTML Templates (`src/app/templates/html.rs`)

Server-side rendering with manual escaping:

```rust
// Dangerous (XSS risk):
format!("<p>{user_input}</p>")

// Safe:
format!("<p>{}</p>", escape_html(user_input))

// escape_html implementation:
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
     .replace('\'', "&#x27;")
}
```

Templates are simple string templates with manual interpolation. No template engine to avoid dependencies.

### 8. CSS Architecture

```css
/* static/css/main.css - Shared styles */
:root {
  --primary-color: #2e7d32;
  --secondary-color: #66bb6a;
  --background: #fafafa;
  --text: #212121;
  --border: #e0e0e0;
  --spacing: 8px;
}

/* Responsive grid system */
.container { max-width: 1200px; margin: 0 auto; padding: var(--spacing); }
.grid { display: grid; gap: var(--spacing); }
@media (max-width: 768px) { .grid { grid-template-columns: 1fr; } }
```

### 9. JavaScript Architecture

```javascript
// static/js/public.js - Customer-facing
class Cart {
  constructor() {
    this.items = new Map();
    this.loadFromStorage();
  }
  add(product, quantity) { /* ... */ }
  checkout() { /* POST /orders */ }
}

// static/js/private.js - Staff area
class Reports {
  async loadReport(from, to) { /* GET /reports */ }
  downloadCSV(from, to) { /* GET /reports.csv */ }
}

// No frameworks, no bundlers - loaded via <script type="module">
```

### 10. Error Handling

Custom error type with structured logging:

```rust
pub enum AppError {
    NotFound(String),
    ValidationError(String),
    AuthError(String),
    DatabaseError(#[source] postgres_error),
    InternalError(String),
}

impl Into<Response<Cursor<Vec<u8>>>> for AppError {
    fn into(self) -> Response<Cursor<Vec<u8>>> {
        // Log with tracing
        tracing::error!(error = %self, "request failed");
        
        // Return proper HTTP status
        match self {
            Self::NotFound(msg) => json_response(404, msg),
            Self::ValidationError(msg) => json_response(400, msg),
            Self::AuthError(msg) => json_response(401, msg),
            Self::DatabaseError(_) => json_response(500, "Internal error"),
            Self::InternalError(_) => json_response(500, "Internal error"),
        }
    }
}
```

## Configuration (Environment Variables)

| Variable | Required | Description | Default |
|----------|----------|-------------|---------|
| `DATABASE_URL` | Yes | PostgreSQL connection string | - |
| `LISTEN_ADDR` | No | Address to bind | `0.0.0.0:8080` |
| `ADMIN_USERNAME` | Yes | Initial admin username | - |
| `ADMIN_PASSWORD` | Yes | Initial admin password (hashed at runtime) | - |
| `SESSION_SECRET` | Yes | Secret for session token generation | - |
| `NODE_ENV` | No | Environment mode | `development` |
| `LOG_LEVEL` | No | Logging verbosity | `info` |

## Testing Strategy

### Unit Tests
- Service logic (order validation, report calculation)
- Security utilities (hashing, CSRF token generation)
- Template escaping

### Integration Tests
```rust
// Runs against real PostgreSQL when DATABASE_URL is set
#[cfg(feature = "integration-tests")]
mod integration {
    #[tokio::test]
    async fn test_order_creation() {
        // Setup fresh DB via migrations
        // Test public order flow
        // Verify order stored correctly
    }
    
    #[tokio::test]
    async fn test_private_access_denied() {
        // Verify 401 without cookie
        // Verify 302 redirect to login
    }
}
```

### Test Database
- Created fresh for each integration test suite
- Migrations run automatically
- Rolled back after test completes

## Docker Configuration

### Multi-stage Dockerfile
```dockerfile
# Stage 1: Builder
FROM rust:1.75-slim as builder
WORKDIR /app
COPY . .
RUN cargo build --release

# Stage 2: Runtime
FROM debian:bookworm-slim
RUN useradd -m -u 1000 appuser
WORKDIR /app
COPY --from=builder /app/target/release/tapeo .
COPY --from=builder /app/migrations ./migrations
USER appuser
EXPOSE 8080
HEALTHCHECK CMD curl -f http://localhost:8080/health || exit 1
CMD ["./tapeo"]
```

### docker-compose.yml
```yaml
version: '3.8'
services:
  app:
    build: .
    environment:
      DATABASE_URL: postgres://postgres:postgres@db:5432/tapeo
      ADMIN_USERNAME: admin
      ADMIN_PASSWORD: changeme
      SESSION_SECRET: ${SESSION_SECRET}
    depends_on:
      db:
        condition: service_healthy
    ports:
      - "8080:8080"
  
  db:
    image: postgres:15-alpine
    environment:
      POSTGRES_USER: postgres
      POSTGRES_PASSWORD: postgres
      POSTGRES_DB: tapeo
    volumes:
      - tapeo-db:/var/lib/postgresql/data
    healthcheck:
      test: pg_isready -U postgres
      interval: 5s
      retries: 5

volumes:
  tapeo-db:
```

## Security Considerations

| Threat | Mitigation |
|--------|------------|
| SQL Injection | Parameterized queries exclusively |
| XSS | HTML escape all user input, use `textContent` in JS |
| CSRF | Double-submit cookie pattern in private area |
| Session Hijacking | HttpOnly + Secure + SameSite cookies |
| Brute Force | Argon2id with high cost parameters |
| Info Leakage | Generic error messages, no stack traces in production |

## Performance Considerations

- **Connection Pooling**: 10 PostgreSQL connections, reused across requests
- **Static Files**: Served directly from disk, no DB queries
- **Report Queries**: Indexed on `orders.created_at`, materialized views for frequent date ranges (future optimization)
- **Blocking Server**: Each request handled on separate thread (tiny_http default), sufficient for low-traffic take-away use case

## Future Considerations

- WebSocket push for real-time order status updates (staff view)
- Inventory management integration
- SMS notifications for order status
- Analytics dashboard
