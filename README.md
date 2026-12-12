# Tapeo - Web Application for Take-Away Food Company

Tapeo is a Rust web application for a take-away food company, featuring a public ordering interface for customers and a private staff reporting area.

## Features

- **Public Ordering Interface**: Customers can browse the menu, add items to cart, and place orders
- **Private Staff Area**: Staff can manage orders and generate financial reports
- **Secure Authentication**: Argon2 password hashing with HTTP-only, secure cookies
- **CSRF Protection**: Double-submit cookie pattern for CSRF prevention
- **PostgreSQL Database**: Versioned migrations with connection pooling
- **Docker Support**: Multi-stage build with non-root user and health checks

## Tech Stack

### Backend
- **Language**: Rust 2021 Edition
- **HTTP Server**: tiny_http (no web frameworks)
- **Database**: PostgreSQL 15+
- **Connection Pool**: deadpool-postgres
- **Async Runtime**: tokio
- **Password Hashing**: argon2
- **Decimal Handling**: rust_decimal (for accurate money calculations)
- **Timestamps**: chrono
- **Unique IDs**: uuid
- **Logging**: tracing with tracing-subscriber

### Frontend
- **Plain HTML/CSS/JavaScript** (no frameworks, no bundlers, no CDN dependencies)

## Requirements

- Rust 1.75 or later
- PostgreSQL 15 or later
- Docker and Docker Compose (for containerized deployment)

## Installation

### Local Development

1. **Clone the repository**
   ```bash
   git clone <repository-url>
   cd tapeo
   ```

2. **Install dependencies**
   ```bash
   cargo build
   ```

3. **Set up environment variables**
   ```bash
   cp .env.example .env
   # Edit .env with your configuration
   ```

4. **Set up PostgreSQL**
   ```bash
   # Create the database
   createdb tapeo
   
   # Or using psql
   psql -U postgres -c "CREATE DATABASE tapeo;"
   ```

5. **Run the application**
   ```bash
   cargo run
   ```

### Docker Deployment

1. **Start with Docker Compose**
   ```bash
   docker-compose up --build
   ```

2. **Access the application**
   - Public interface: http://localhost:8080
   - Staff login: http://localhost:8080/private/login
   - Health check: http://localhost:8080/health

   Default admin credentials (change in .env):
   - Username: admin
   - Password: changeme123

## Configuration

Environment variables (see `.env.example`):

| Variable | Description | Default |
|----------|-------------|---------|
| `DATABASE_URL` | PostgreSQL connection string | postgres://postgres:postgres@localhost:5432/tapeo |
| `LISTEN_ADDR` | HTTP server address | 0.0.0.0:8080 |
| `ADMIN_USERNAME` | Admin user username | admin |
| `ADMIN_PASSWORD` | Admin user password | changeme123 |
| `SESSION_SECRET` | Secret for session cookies | (must be 32+ chars) |
| `LOG_LEVEL` | Log level (trace/debug/info/warn/error) | info |
| `NODE_ENV` | Environment (development/production) | development |

## Testing

### Running Unit Tests
```bash
cargo test
```

This runs all unit tests including:
- Password hashing and verification tests
- CSRF token generation and validation tests
- Session token generation tests
- HTML escaping tests
- Cookie configuration tests

### Test Coverage
The current test suite covers:
- Security utilities (hashing, CSRF, sessions)
- Password verification flow
- Token uniqueness validation

## Project Structure

```
tapeo/
├── Cargo.toml              # Dependencies and project metadata
├── Dockerfile              # Multi-stage Docker build
├── docker-compose.yml      # Docker Compose configuration
├── .env.example            # Environment variable template
├── DESIGN.md               # Architecture and design decisions
├── README.md               # This file
├── migrations/             # Database migrations
│   ├── 001_schema.sql      # Core tables
│   ├── 002_seed_menu.sql   # Initial menu data
│   └── 003_indexes.sql     # Performance indexes
├── src/
│   ├── main.rs             # Application entry point
│   ├── config.rs           # Configuration loading
│   ├── database.rs         # Database utilities
│   ├── db/                 # Database module
│   │   ├── mod.rs
│   │   ├── pool.rs         # Connection pooling
│   │   └── migrations.rs   # Migration runner
│   ├── app/                # Application layer
│   │   ├── mod.rs
│   │   ├── error.rs        # Error types
│   │   ├── handlers/       # HTTP handlers
│   │   │   ├── mod.rs
│   │   │   ├── public_handlers.rs
│   │   │   └── private_handlers.rs
│   │   ├── models/         # Data models
│   │   │   ├── mod.rs
│   │   │   ├── order.rs
│   │   │   ├── product.rs
│   │   │   └── report.rs
│   │   ├── services/       # Business logic
│   │   │   ├── mod.rs
│   │   │   ├── auth.rs
│   │   │   ├── menu.rs
│   │   │   ├── order.rs
│   │   │   └── report.rs
│   │   └── templates/      # HTML templates
│   │       ├── mod.rs
│   │       ├── html.rs
│   │       └── csv.rs
│   ├── http/               # HTTP server
│   │   └── server.rs
│   ├── security/           # Security utilities
│   │   ├── mod.rs
│   │   ├── cookies.rs
│   │   ├── csrf.rs
│   │   └── hash.rs
│   └── tests/              # Tests
│       └── mod.rs
└── static/                 # Static assets
    ├── css/
    └── js/
```

## Security Features

- **Password Hashing**: Argon2id with m=65536, t=3, p=4
- **Session Security**: HttpOnly, Secure, SameSite=Strict cookies
- **CSRF Protection**: Double-submit cookie pattern
- **SQL Injection Prevention**: Parameterized queries
- **XSS Prevention**: HTML escaping for all user inputs
- **Non-root Container**: Application runs as non-root user in Docker

## API Endpoints

### Public Routes
- `GET /` - Home page
- `GET /menu` - Browse menu
- `POST /orders` - Create order
- `GET /orders/{number}` - Check order status
- `GET /health` - Health check

### Private Routes (requires authentication)
- `GET /private/login` - Staff login page
- `POST /private/auth/login` - Login action
- `POST /private/auth/logout` - Logout
- `GET /private/dashboard` - Staff dashboard
- `GET /private/reports` - Reports page
- `GET /private/reports.csv` - Export reports as CSV
- `GET /private/orders` - Order management
- `POST /private/orders/{number}/status` - Update order status

## License

MIT License - see LICENSE file for details.

## Development

### Building from Source
```bash
cargo build --release
```

### Running with Docker
```bash
docker-compose build
docker-compose up
```

### Logs
```bash
# View application logs
docker-compose logs -f app

# View database logs
docker-compose logs -f db
```

## Troubleshooting

### Common Issues

1. **Database connection failed**
   - Ensure PostgreSQL is running
   - Check DATABASE_URL in .env
   - Verify database exists

2. **Migrations failed**
   - Check migration files in `migrations/` directory
   - Ensure PostgreSQL version is 15+
   - Check logs for specific error

3. **Port already in use**
   - Change LISTEN_ADDR in .env
   - Or stop conflicting service: `lsof -i :8080`

For more issues, check the application logs with `cargo run` output or Docker logs.
