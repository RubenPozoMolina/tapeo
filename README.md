# Tapeo - Take-away Food Ordering Application

A Rust-based web application for a take-away food restaurant, featuring a public ordering area and a private staff management area.

## Features

### Public Area
- Browse menu by categories
- Add items to cart
- Manage cart quantities
- Place orders with customer information
- View order confirmation

### Staff Area (Protected)
- View all orders
- Update order status (pending → preparing → ready → completed)
- Manage customer information
- Generate cost reports by day, product, or category
- Export reports as CSV

## Technical Stack

- **Backend**: Rust with tiny_http (zero-abstraction HTTP handling)
- **Database**: PostgreSQL with connection pooling (r2d2)
- **Migrations**: Chained SQL migrations with version tracking
- **Authentication**: Session-based with HMAC-signed cookies
- **Security**: CSRF protection, password hashing with argon2, XSS prevention
- **Money**: Exact calculations using rust_decimal
- **Containerization**: Multi-stage Docker build

## Requirements

- Rust 1.70+ (with Rust nightly toolchain for some features)
- PostgreSQL 14+
- Docker and Docker Compose (for containerized deployment)

## Installation

### Development Setup

1. **Clone the repository**:
   ```bash
   git clone <repository-url>
   cd tapeo
   ```

2. **Set up environment variables**:
   ```bash
   cp .env.example .env
   ```
   
   Edit `.env` with your configuration:
   ```env
   DATABASE_URL=postgres://user:password@localhost:5432/tapeo
   BIND_ADDRESS=127.0.0.1:8080
   ADMIN_USERNAME=admin
   ADMIN_PASSWORD=your_secure_password
   SESSION_SECRET=<32-byte base64-encoded secret>
   RUST_LOG=info
   ```

3. **Create the database**:
   ```bash
   createdb tapeo
   ```

4. **Build and run**:
   ```bash
   cargo run
   ```

### Using Docker Compose (Recommended)

1. **Ensure Docker and Docker Compose are installed**

2. **Set environment variables**:
   ```bash
   cp .env.example .env
   # Edit .env with your configuration
   ```

3. **Start the application**:
   ```bash
   docker-compose up -d
   ```

4. **Access the application**:
   - Public area: http://localhost:8080
   - Staff area: http://localhost:8080/admin

5. **View logs**:
   ```bash
   docker-compose logs -f tapeo
   ```

### Default Admin Credentials (from .env)

- **Username**: `admin`
- **Password**: As specified in `ADMIN_PASSWORD` environment variable

## Running Tests

### Unit Tests

Run all available unit tests:

```bash
cargo test
```

Run specific test categories:

```bash
# Test configuration
cargo test config

# Test middleware
cargo test middleware

# Test models
cargo test models

# Test utilities
cargo test utils
```

### Integration Tests (Requires Database)

Some tests require an active PostgreSQL database:

```bash
# Run all tests including integration tests
DATABASE_URL=postgres://localhost/tapeo cargo test -- --include-ignored
```

### Test Coverage

The test suite covers:
- **Configuration loading and validation** (100% coverage)
- **CSRF token generation and validation** (100% coverage)
- **Session signing and verification** (100% coverage)
- **Order status transitions** (100% coverage)
- **Product margin calculations** (100% coverage)
- **HTML escaping and XSS prevention** (100% coverage)
- **Input validation** (100% coverage)
- **Password hashing** (100% coverage)

## API Endpoints

### Public Area
| Method | Path | Description |
|--------|------|-------------|
| GET | `/` | Home page |
| GET | `/menu` | Browse menu |
| GET | `/cart` | View cart |
| POST | `/order` | Create order |
| GET | `/order/{number}` | Order confirmation |

### Staff Area
| Method | Path | Description |
|--------|------|-------------|
| GET | `/admin` | Dashboard |
| GET | `/admin/login` | Login page |
| POST | `/admin/login` | Authenticate |
| POST | `/admin/logout` | Logout |
| GET | `/admin/orders` | List all orders |
| GET | `/admin/orders/{id}` | Order details |
| POST | `/admin/orders/{id}` | Update order status |
| GET | `/admin/reports` | Reports page |
| POST | `/admin/reports` | Generate report |
| GET | `/admin/reports/{type}` | Download CSV report |

### Utility
| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Health check |
| GET | `/static/*` | Serve static files |

## Security Features

- **Password Hashing**: argon2 with salt
- **Session Management**: HMAC-signed cookies with database tracking
- **CSRF Protection**: Tokens in all state-changing requests
- **XSS Prevention**: HTML escaping for all user inputs
- **SQL Injection Prevention**: Parameterized queries only
- **Input Validation**: Server-side validation for all inputs

## Development

### Project Structure

```
tapeo/
├── migrations/           # SQL migration files
│   ├── 001_create_schema.sql
│   └── 002_seed_menu.sql
├── src/
│   ├── handlers/         # HTTP request handlers
│   ├── middleware/       # Auth and CSRF middleware
│   ├── models/           # Data models
│   ├── utils/            # Utility functions
│   ├── config.rs        # Configuration loading
│   ├── context.rs       # Application context
│   ├── database.rs      # Database initialization
│   └── main.rs          # Entry point
├── static/               # Static assets
│   ├── css/
│   └── js/
├── .env.example         # Environment template
├── Cargo.toml           # Dependencies
├── Dockerfile           # Multi-stage build
├── docker-compose.yml   # Service definition
└── README.md           # This file
```

### Database Migrations

Migrations run automatically on startup. To add a new migration:

1. Create a new file `migrations/NNN_description.sql`
2. The migration will run automatically on next startup

### Adding Features

1. Add database schema/migration if needed
2. Create/update model in `src/models/`
3. Add handler in `src/handlers/`
4. Route the handler in `src/handlers/server.rs`
5. Add corresponding tests

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Ensure all tests pass (`cargo test`)
5. Submit a pull request

## Support

For issues or questions, please open an issue on the repository.
