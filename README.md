# Tapeo - Takeaway Food Ordering System

A modern web application for ordering takeaway food with administrative management features.

## Features

- **Public Ordering Area**: Browse menu, add items to cart, and place orders
- **Admin Dashboard**: Manage orders, view reports, and track revenue
- **Modern UI**: Clean, responsive design with dark mode support
- **Secure Authentication**: Argon2 password hashing and session-based auth
- **Real-time Order Management**: Track order status through the workflow
- **CSV Reports**: Export cost and revenue reports

## Technology Stack

- **Backend**: Rust with `tiny_http` (no web frameworks)
- **Database**: PostgreSQL with deadpool connection pooling
- **Security**: Argon2id password hashing, CSRF protection
- **Frontend**: Plain HTML/CSS/JavaScript (no frameworks)
- **Deployment**: Docker with multi-stage build

## Prerequisites

- Rust 1.70+ (install via [rustup](https://rustup.rs/))
- PostgreSQL 14+ (or use Docker Compose)
- Node.js (optional, for development tools)

## Installation

### 1. Clone the Repository

```bash
git clone https://github.com/your-org/tapeo.git
cd tapeo
```

### 2. Set Up Environment Variables

Copy the example environment file and customize it:

```bash
cp .env.example .env
```

Edit `.env` with your configuration:

```env
# Server configuration
PORT=8080
HOST=0.0.0.0

# Database (update credentials as needed)
DATABASE_URL=postgresql://tapeo:tapeo@localhost:5432/tapeo?sslmode=disable

# Session security (generate a random 32+ character string)
SESSION_SECRET=your-random-32-character-secret-here

# Admin credentials
ADMIN_USERNAME=admin
ADMIN_PASSWORD=your-secure-password

# Paths
STATIC_PATH=static
MIGRATIONS_PATH=migrations

# Logging
RUST_LOG=info
```

### 3. Set Up PostgreSQL

#### Option A: Using Docker Compose (Recommended)

```bash
# Start PostgreSQL container
docker-compose up -d db

# Wait for database to be ready
docker-compose logs -f db
```

#### Option B: Local PostgreSQL

1. Create the database and user:
```bash
sudo -u postgres psql -c "CREATE USER tapeo WITH PASSWORD 'tapeo';"
sudo -u postgres psql -c "CREATE DATABASE tapeo OWNER tapeo;"
sudo -u postgres psql -c "GRANT ALL PRIVILEGES ON DATABASE tapeo TO tapeo;"
```

2. Update `DATABASE_URL` in `.env` with your credentials.

### 4. Build and Run

```bash
# Build the application
cargo build --release

# Run the application
cargo run --release

# Or use Docker
docker-compose up --build
```

The application will be available at `http://localhost:8080`

## Running the Application

### Development Mode

```bash
# With hot reload (using cargo-watch)
cargo watch -x run

# Or just run normally
cargo run
```

### Production Mode

```bash
# Build release binary
cargo build --release

# Run optimized binary
./target/release/tapeo

# Or use Docker in production
docker-compose -f docker-compose.prod.yml up -d
```

## Testing

### Unit Tests (No Database Required)

Run tests that don't need a database:

```bash
cargo test --test unit
```

### Integration Tests (Requires PostgreSQL)

Integration tests require a running PostgreSQL database with matching credentials.

1. Set up the test database:

```bash
# Update TAPEO_TEST_DB_URL in your environment
export TAPEO_TEST_DB_URL="postgresql://postgres:postgres@localhost:5432/tapeo_test?sslmode=disable"

# Or create .env.test:
# TAPEO_TEST_DB_URL=postgresql://postgres:postgres@localhost:5432/tapeo_test?sslmode=disable
```

2. Run integration tests:

```bash
cargo test --test integration
```

### Smoke Tests

Ensure the server is running first, then:

```bash
./scripts/smoke-test.sh
```

### Running All Tests

```bash
# Run all tests
cargo test

# With database tests (when PostgreSQL is available)
TAPEO_TEST_DB_URL="postgresql://your-db-url" cargo test
```

## Project Structure

```
tapeo/
├── Cargo.toml           # Project manifest
├── README.md            # This file
├── .env.example         # Environment template
├── Dockerfile           # Production container build
├── docker-compose.yml   # Development services
├── migrations/          # Database migrations
│   ├── 001_create_schema.sql
│   └── 002_seed_menu.sql
├── src/
│   ├── main.rs          # Application entry point
│   ├── app.rs           # Server setup and routing
│   ├── config.rs        # Configuration loading
│   ├── db.rs            # Database connection pool
│   ├── handlers.rs      # HTTP request handlers
│   ├── models.rs        # Data structures
│   ├── errors.rs        # Error types
│   └── utils/
│       ├── crypto.rs    # Password hashing, tokens
│       └── validators.rs # Input validation
├── static/              # Static assets
│   ├── css/             # Stylesheets
│   │   ├── variables.css  # Design tokens
│   │   ├── main.css       # Public area styles
│   │   └── admin.css      # Admin area styles
│   └── js/              # JavaScript
│       ├── public.js      # Public area logic
│       └── admin.js       # Admin area logic
├── templates/           # HTML templates
└── tests/
    ├── unit.rs          # Unit tests
    └── integration/     # Integration tests
        ├── main.rs
        ├── test_menu.rs
        ├── test_order.rs
        ├── test_security.rs
        └── test_look_and_feel.rs
```

## API Endpoints

### Public API

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/` | Home page |
| GET | `/menu` | Menu page |
| GET | `/api/menu` | JSON menu listing |
| GET | `/api/menu/search?q=...` | Search menu items |
| POST | `/api/orders` | Create a new order |
| GET | `/health` | Health check |

### Admin API

| Method | Endpoint | Description |
|--------|----------|-------------|
| POST | `/admin/login` | Admin login |
| POST | `/admin/logout` | Admin logout |
| GET | `/admin/dashboard` | Dashboard with KPIs |
| GET | `/admin/orders` | Order management |
| PUT | `/admin/orders/{id}/status` | Update order status |
| GET | `/admin/reports` | Reports page |
| GET | `/api/reports/cost` | Cost report JSON |
| GET | `/api/reports/cost/export` | CSV export |

## Configuration Reference

| Variable | Description | Default | Required |
|----------|-------------|---------|----------|
| `PORT` | Server port | `8080` | No |
| `HOST` | Server bind address | `0.0.0.0` | No |
| `DATABASE_URL` | PostgreSQL connection string | - | Yes |
| `SESSION_SECRET` | Secret for session hashing | - | Yes |
| `ADMIN_USERNAME` | Admin login username | `admin` | No |
| `ADMIN_PASSWORD` | Admin login password | - | Yes |
| `STATIC_PATH` | Static files directory | `static` | No |
| `MIGRATIONS_PATH` | Migrations directory | `migrations` | No |
| `RUST_LOG` | Log level | `info` | No |

## Order Status Workflow

Orders progress through these statuses:
1. **received** - Order placed
2. **preparing** - Kitchen started preparation
3. **ready** - Order ready for pickup
4. **delivered** - Customer picked up order
5. **cancelled** - Order cancelled

## Security Features

- **Password Hashing**: Argon2id with OWASP recommended parameters
- **Session Management**: Server-side sessions with HttpOnly cookies
- **CSRF Protection**: Token-based CSRF protection on state-changing operations
- **SQL Injection Prevention**: Parameterized queries throughout
- **XSS Prevention**: HTML escaping on user input
- **Input Validation**: Server-side validation for all inputs

## Troubleshooting

### Database Connection Failed

```
error: password authentication failed for user "tapeo"
```

Ensure PostgreSQL is running and credentials in `.env` match your database setup.

### Port Already in Use

```
error: Address already in use (os error 98)
```

Change the `PORT` environment variable or stop the process using port 8080.

### Migrations Not Running

Make sure `MIGRATIONS_PATH` points to the correct location of SQL migration files.

### Integration Tests Fail

Integration tests require a running PostgreSQL database. Run unit tests only with:

```bash
cargo test --test unit
```

## License

MIT License - see LICENSE file for details.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests for new functionality
5. Ensure all tests pass
6. Submit a pull request

## Smoke Test

A smoke test script (`scripts/smoke-test.sh`) is included to verify the basic functionality of the application.

### Running the Smoke Test

With the Docker stack running:

```bash
# Set the correct port if using different port
export TAPEO_PORT=3500

# Run the smoke test
./scripts/smoke-test.sh
```

The smoke test:
- Waits for the application to be ready
- Tests API endpoints (health, menu, orders)
- Verifies static assets (CSS, JS) are served correctly
- Checks HTML page structure
- Tests authentication flow (login page, protected pages)

### Smoke Test Output

A successful smoke test will show:
```
Testing application at: http://localhost:3000
Application is ready!
[✓] Health check
[✓] Menu API
[✓] Order creation
[✓] Static assets (CSS, JS)
[✓] HTML pages
```

### Smoke Test Requirements

- Docker Compose stack must be running
- Port must be accessible (default: 3000 or 3500 in development)
- Environment variables must match docker-compose.yml setup
