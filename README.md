# Tapeo - Take-Away Food Ordering System

A modern, fast take-away food ordering web application built with Rust and PostgreSQL.

## Features

### Public Area (No Registration Required)
- Browse menu with categorized products
- Add items to cart with quantity management
- Submit orders with pickup time selection
- Order confirmation

### Staff Area (Login Required)
- Dashboard with order statistics
- View and manage all orders (update status)
- Daily reports with revenue and margin analytics
- CSV export of orders
- Product and category sales reports

## Technology Stack

- **Backend**: Rust 2021 edition
- **HTTP Server**: tiny_http (low-level, no framework)
- **Database**: PostgreSQL with tokio-postgres
- **Connection Pooling**: deadpool-postgres
- **Authentication**: Argon2 password hashing, server-side sessions
- **Security**: HttpOnly cookies, CSRF protection, parameterized queries
- **Frontend**: Vanilla HTML/CSS/JavaScript (no frameworks)
- **Money Handling**: rust_decimal for precise calculations
- **Containerization**: Docker with multi-stage build

## Security Features

- Password hashing with Argon2 (time=3, memory=65536, parallelism=4)
- Server-side sessions stored in PostgreSQL
- HttpOnly, Secure, SameSite cookies
- CSRF token validation on form submissions
- SQL parameterized queries (no SQL injection)
- HTML escaping (no XSS)
- Non-root container user

## Quick Start

### Prerequisites

- Docker and Docker Compose
- Rust toolchain (for local development)

### Using Docker Compose (Recommended)

1. Copy the example environment file:
   ```bash
   cp .env.example .env
   ```

2. Edit `.env` and set your desired credentials:
   ```
   TAPEO_DATABASE_URL=postgresql://tapeo:tapeo_secret@db:5432/tapeo
   TAPEO_SESSION_SECRET=your-32-character-minimum-secret-key
   TAPEO_ADMIN_USERNAME=admin
   TAPEO_ADMIN_PASSWORD=changeme
   ```

3. Start the application:
   ```bash
   docker compose up --build
   ```

4. Access the application:
   - Public menu: http://localhost:8080/menu
   - Admin login: http://localhost:8080/admin/login (use admin/changeme)

### Local Development

1. Set environment variables:
   ```bash
   export TAPEO_DATABASE_URL=postgresql://user:pass@localhost:5432/tapeo
   export TAPEO_SESSION_SECRET=your-32-character-minimum-secret-key
   export TAPEO_ADMIN_USERNAME=admin
   export TAPEO_ADMIN_PASSWORD=changeme
   ```

2. Ensure PostgreSQL is running and database exists.

3. Start the application:
   ```bash
   cargo run
   ```

## Testing

### Run All Tests
```bash
cargo test
```

### Run Unit Tests Only
```bash
cargo test --lib
```

### Run Integration Tests
```bash
cargo test --test integration_tests
```

### Run Tests with Database
Make sure PostgreSQL is running, then:
```bash
export TEST_DATABASE_URL=postgresql://user:pass@localhost:5432/tapeo_test
cargo test
```

## Project Structure

```
tapeo/
├── Cargo.toml              # Dependencies and package info
├── Dockerfile              # Multi-stage Docker build
├── docker-compose.yml      # Application + PostgreSQL services
├── .env.example            # Environment variables template
├── migrations/
│   ├── 001_init.sql        # Database schema
│   └── 002_seed_menu.sql   # Sample menu data
├── src/
│   ├── lib.rs              # Module declarations
│   ├── main.rs             # Entry point
│   ├── app.rs              # Application initialization
│   ├── auth.rs             # Password hashing
│   ├── config.rs           # Configuration loading
│   ├── db/
│   │   ├── mod.rs          # Database module
│   │   └── queries.rs      # All SQL queries
│   ├── error.rs            # Error types
│   ├── http/
│   │   ├── handlers.rs     # Request handlers
│   │   ├── responses.rs    # Response builders
│   │   ├── router.rs       # URL routing
│   │   ├── server.rs       # HTTP server
│   │   └── templates.rs    # HTML templates
│   ├── models.rs           # Data structures
│   ├── session.rs          # Session management
│   └── validation.rs       # Input validation
├── static/
│   ├── css/
│   │   ├── main.css        # Public area styles
│   │   └── admin.css       # Admin area styles
│   └── js/
│       └── cart.js         # Cart functionality
└── tests/
    ├── integration_tests.rs # End-to-end tests
    ├── auth_tests.rs        # Auth module tests
    └── validation_tests.rs  # Validation tests
```

## API Endpoints

### Public
- `GET /` - Home page
- `GET /menu` - View menu
- `GET /cart` - View cart
- `POST /submit-order` - Submit order
- `GET /confirmation/{id}` - Order confirmation
- `GET /api/health` - Health check

### Admin
- `GET /admin/login` - Login page
- `POST /admin/login` - Login submit
- `GET /admin/logout` - Logout
- `GET /admin/dashboard` - Dashboard
- `GET /admin/orders` - View orders
- `POST /admin/update-status` - Update order status
- `GET /admin/reports` - View reports
- `GET /admin/csv-export` - Export orders as CSV

## Environment Variables

| Variable | Required | Description |
|----------|----------|-------------|
| `TAPEO_DATABASE_URL` | Yes | PostgreSQL connection string |
| `TAPEO_SESSION_SECRET` | Yes | Secret for session cookies (min 32 chars) |
| `TAPEO_ADMIN_USERNAME` | Yes | Admin account username |
| `TAPEO_ADMIN_PASSWORD` | Yes | Admin account password |

## Testing

### Unit Tests
Run unit tests:
```bash
cargo test
```

### Smoke Test
Run end-to-end smoke tests against a running application:
```bash
# First start the application
docker compose up -d

# Wait for it to be ready, then run:
bash scripts/smoke-test.sh
```

The smoke test verifies:
- All public pages load (home, menu, cart)
- Static assets (CSS, JS) load correctly with proper Content-Types
- Admin login works with documented credentials
- Protected routes require authentication
- Admin dashboard, orders, and reports pages load
- CSV export returns valid data
- Wrong passwords are rejected

## License

This project is licensed under the MIT License - see the LICENSE file for details.

Copyright (c) 2026 Ruben Pozo Molina

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Ensure all tests pass
5. Submit a pull request
