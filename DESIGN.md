# Tapeo — Technical Design

Tapeo is a take-away food ordering web application:

- **Public area**: customers browse the menu, build a cart and place a pickup order — no registration.
- **Private area**: staff log in to view cost reports (totals, breakdowns by day / product / category) with CSV export, manage order statuses, and see a KPI dashboard.

This document fixes the stack, the project structure and the main components. It is the contract for the implementation phase.

---

## 1. Technology Stack

### Backend (Rust, **no web framework**)

| Concern | Choice | Rationale |
|---|---|---|
| HTTP server | `tiny_http` (plain, synchronous worker threads) | Explicitly allowed low-level crate; not a framework. No actix/axum/rocket/warp/tide. |
| Async runtime | `tokio` (rt-multi-thread), used **only** for database access | The postgres driver is async; we must not call `block_on` inside async code — instead async DB work runs on a dedicated tokio runtime owned by the app. |
| Postgres driver | `tokio-postgres` with `deadpool-postgres` connection pool | Parameterized queries only (`$1`, `$2`, …); no string-built SQL. |
| Money | `rust_decimal` | Exact arithmetic for costs, revenue, margins. Never floats for money. |
| Password hashing | `argon2` (Argon2id, m=64 MiB, t=3, p=4) | Spec requires argon2 or bcrypt; argon2 chosen. |
| Serialization | `serde` + `serde_json` | JSON endpoints and request bodies. |
| Config | `env`-style manual parsing + `dotenvy` for local dev only | Env vars only; no config file in production. |
| Logging | `tracing` + `tracing-subscriber` (JSON output) | Structured logging; no `println!` for diagnostics. |
| Time | `chrono` / `time` | Pickup-time validation, report date ranges. |
| Random | `rand` + `base64` | Session tokens, CSRF tokens, order numbers. |

### Frontend (no frameworks, no bundler, no CDN)

| Concern | Choice |
|---|---|
| Pages | Server-rendered HTML templates kept as **files** (`templates/`), rendered by a tiny in-house template renderer (simple `{{placeholder}}` substitution with automatic HTML escaping). No template framework dependency required; markup never lives in long Rust strings. |
| Data | `fetch()` against JSON `/api/*` endpoints for dynamic parts (menu grid, reports). |
| Styling | Plain CSS with `:root` custom properties (design system), one stylesheet per area plus a shared base. |
| Scripts | Plain ES6 modules / classic scripts served from `static/js/`. |
| Cart state | `localStorage` (survives reloads; synced to server only at checkout). |
| Fonts/icons | System font stack; inline SVG icons and CSS gradients only. |

### Database

PostgreSQL 15+. Versioned SQL migrations in `migrations/`, applied automatically on startup in filename order, tracked in a `schema_migrations` table, each migration run inside a transaction.

### Testing

- Unit tests (`#[cfg(test)]` in source): validators, escaping, CSV quoting, order-number generation, cost math.
- Integration tests in `tests/` talking to the **real server over HTTP** against a **real PostgreSQL** (throwaway database per run, created/dropped by the harness).
- `scripts/smoke-test.sh` for end-to-end verification of a running stack (docker compose).

### DevOps

Multi-stage `Dockerfile` producing a small non-root image with a `HEALTHCHECK` hitting `/health`. `docker-compose.yml` with app + postgres (named volume, healthchecks). `.env.example` documents every variable.

---

## 2. Project Structure

```
tapeo/
├── Cargo.toml                  # dependencies (see §1)
├── DESIGN.md                   # this document
├── README.md                   # run / deploy / test instructions
├── LICENSE                     # MIT
├── .env.example                # all configuration variables, documented
├── .gitignore
├── Dockerfile                  # multi-stage: cargo chef-style build → slim runtime
├── docker-compose.yml          # app + postgres with volume & healthchecks
├── migrations/
│   ├── 001_create_schema.sql    # schema: orders, order_items, users, categories, products, schema_migrations
│   ├── 002_seed_menu.sql        # sample categories and products with unit_cost + sale_price
│   └── 003_seed_admin.sql       # initial administrator (hash from env via placeholders)
├── src/
│   ├── main.rs                 # entry: load config → init logging → run server
│   ├── lib.rs                  # library root shared with the integration tests
│   ├── config.rs               # Config::from_env() — every env var, validated
│   ├── error.rs                # AppError enum → HTTP status mapping
│   ├── logging.rs              # tracing subscriber setup
│   ├── runtime.rs              # shared multi-thread tokio runtime bridge: tiny_http worker
│   │                           #   threads call runtime::block_on from OUTSIDE the runtime
│   ├── server.rs               # wires config, pool, router; tiny_http server loop
│   ├── router.rs               # static route table (method + path segments), static files,
│   │                           #   error rendering, catch_unwind around every handler
│   ├── handlers_public.rs      # home, menu page, /api/menu, checkout, confirmation
│   ├── handlers_admin.rs       # login/logout, /admin menu, dashboard, orders, reports
│   ├── repository.rs           # all SQL access (deadpool pool, parameterized queries only)
│   ├── model.rs                # domain structs + serde + DB row mapping
│   ├── service.rs              # order placement and cost-report business logic
│   ├── validation.rs           # order validation: availability, quantities, phone,
│   │                           #   name, pickup-in-future, date ranges
│   ├── session.rs              # in-memory session store (token → user, 12h TTL)
│   ├── security.rs             # argon2id hash/verify, token generation, HTML escaping
│   ├── template.rs             # file-based {{key}} template engine (values pre-escaped)
│   └── web.rs                  # request/response helpers: JSON, redirects, cookies, queries
├── templates/
│   ├── home.html               # hero, how-it-works, footer
│   ├── menu.html               # category chips, search, product grid, checkout form + summary
│   ├── confirmation.html       # order number, items, pickup details
│   ├── login.html              # centered card, error alert
│   ├── admin-menu.html         # administration landing menu (post-login destination)
│   ├── dashboard.html          # KPI cards
│   ├── orders.html             # orders table with per-row status management
│   └── reports.html            # date range picker, totals, by-day table, bar charts, CSV link
├── static/
│   ├── css/
│   │   ├── base.css            # :root design tokens, reset, typography
│   │   ├── public.css          # public area components
│   │   └── admin.css           # private area components
│   └── js/
│       ├── common.js           # money formatting, escaping, toasts, nav toggle
│       ├── cart.js             # localStorage cart, drawer, summary
│       ├── menu.js             # fetch /api/menu, filter, search, add-to-cart, checkout
│       └── admin.js            # status updates, reports rendering, CSV export
├── tests/
│   └── integration.rs          # spawns the real binary against a throwaway PostgreSQL DB,
│                               #   exercises the full HTTP surface end to end
└── scripts/
    ├── smoke-test.sh           # end-to-end check against a running deployment
    └── dev-server.sh           # local development helper
```

---

## 3. HTTP Layer Design (no framework)

`tiny_http::Server::http(addr)` in `main.rs`; each request is served by a worker thread. There is **no `block_on` inside async code**: the process owns a single tokio multi-thread runtime (created in `app.rs`, stored in an `Arc`); synchronous handler code obtains the runtime via `Handle::block_on` **only from non-async worker threads** (tiny_http's own threads), which is the standard bridge — but to keep the rule airtight, DB access functions are exposed as `fn(...)` sync wrappers created once at startup that internally use `runtime.block_on` from the calling tiny_http worker thread (which is not inside the runtime). No handler ever spawns work into the runtime and waits on it with `block_on` from async context.

### Routing

A static route table in `handlers/mod.rs`:

```
(method, path-pattern) → handler
```

Path patterns support a few simple segments (e.g. `/order/{number}`, `/admin/orders/{id}/status`). Unknown paths → 404 HTML/JSON depending on `Accept`.

### Request pipeline

1. Parse request (path, query, headers, cookies, body with size limit).
2. Structured access log entry (tracing JSON).
3. Middleware chain for private routes: session cookie → user → CSRF (for mutating methods).
4. Handler returns `Result<Response, AppError>`; `AppError` maps to 400/401/403/404/422/500 with JSON body for `/api/*` and styled HTML error page otherwise. Handlers must never panic: `catch_unwind` is used as a last-resort guard that logs and returns 500.

### Endpoints

**Public**

| Method | Path | Purpose |
|---|---|---|
| GET | `/` | Home landing |
| GET | `/menu` | Menu page |
| GET | `/api/menu` | Menu JSON grouped by category |
| POST | `/api/orders` | Create order (validates server-side) |
| GET | `/order/{number}` | Confirmation page |
| GET | `/health` | Health check (DB ping) |
| GET | `/static/*` | CSS/JS/SVG assets with correct Content-Type |

**Private (session cookie required; mutating ops also CSRF-checked)**

| Method | Path | Purpose |
|---|---|---|
| GET | `/admin/login` | Login page |
| POST | `/admin/login` | Form login → **303 redirect** to `/admin` on success; re-render login with error on failure |
| POST | `/admin/logout` | Logout → 303 to `/admin/login` |
| GET | `/admin` | Administration menu (post-login landing page) |
| GET | `/admin/dashboard` | KPI cards (orders today, revenue, cost, margin) |
| GET | `/admin/orders` | Orders list with status badges |
| POST | `/admin/orders/{id}/status` | Change status (received/preparing/ready/delivered/cancelled) |
| GET | `/admin/reports` | Cost report page (date range) |
| GET | `/api/reports/cost?from=&to=` | Cost report JSON (totals, by day, by product, by category) |
| GET | `/api/reports/cost.csv?from=&to=` | CSV export |

Anonymous access to any private page → 303 to `/admin/login`; private API without session → 401 JSON. The tests cover both.

---

## 4. Database Schema

```sql
categories(id, name UNIQUE, display_order)
products(id, category_id FK, name, description,
         unit_cost NUMERIC(10,2) CHECK >= 0,
         sale_price NUMERIC(10,2) CHECK > 0,
         available BOOLEAN DEFAULT true, display_order)
ingredient_categories(id, name UNIQUE)
product_ingredients(product_id FK, ingredient_category_id FK, cost NUMERIC(10,2),
                    PRIMARY KEY (product_id, ingredient_category_id))
orders(id, order_number UNIQUE, customer_name, customer_phone,
       pickup_time TIMESTAMPTZ, notes,
       status VARCHAR CHECK IN ('received','preparing','ready','delivered','cancelled'),
       created_at TIMESTAMPTZ DEFAULT now())
order_items(id, order_id FK CASCADE, product_id FK, quantity INT CHECK > 0,
            unit_cost, unit_price,                 -- snapshot at order time
            line_cost, line_revenue)
users(id, username UNIQUE, password_hash TEXT, role CHECK IN ('admin','staff'))
sessions are held in memory (token → user, 12h TTL)  -- restart clears sessions, acceptable at this scale
schema_migrations(version INT PRIMARY KEY, applied_at)
```

Key decisions:

- **Order items snapshot cost and price** at purchase time so historical reports stay correct even if the menu changes.
- **Session tokens kept in memory** with a 12h TTL — a restart clears sessions, which is an acceptable trade-off at this scale and keeps the schema minimal.
- Indexes on `orders(created_at)`, `orders(status)`, `products(category_id, available)`.
- All queries are parameterized; no SQL string concatenation anywhere (enforced in review + tests).

### Seed data

Migration `0002/0003` insert sample categories (Starters, Mains, Drinks) and products with unit costs and sale prices. `003_seed_admin.sql` creates the initial administrator using the argon2 hash supplied through the environment; the migration runner substitutes the `{{ADMIN_USERNAME}}` / `{{ADMIN_PASSWORD_HASH}}` placeholders before execution (the hash is computed in Rust, never stored in the repo).

---

## 5. Authentication, Sessions, CSRF

1. **Login**: verify Argon2id hash → create an in-memory session (12h TTL).
2. **Cookie**: `tapeo_session=<token>; HttpOnly; SameSite=Strict; Path=/` (`Secure` toggleable via `COOKIE_SECURE=1` for HTTPS deployments).
3. **CSRF**: a per-session token embedded as a hidden `_csrf` field in every private form; verified on all mutating private requests.
4. **Logout**: drop the session, clear the cookie, 303 to the login page.
5. Failed login: re-render the login form with a generic error message (no user enumeration).

---

## 6. Validation (server-side, authoritative)

Order submission is validated in `validation.rs` and errors are returned field-by-field (HTTP 422 JSON `{errors: {field: message}}`):

| Rule | Error |
|---|---|
| Product ids exist and are available | `product unavailable` |
| quantity ≥ 1 and ≤ 100 per line | `invalid quantity` |
| customer name non-empty, ≤ 200 chars | `invalid name` |
| phone matches loose E.164/digits pattern (7–15 digits) | `invalid phone` |
| pickup time parses and is strictly in the future (within 30 days) | `pickup time must be in the future` |
| notes ≤ 1000 chars | `notes too long` |

Prices/costs are never taken from the client — totals are computed from DB values.

---

## 7. Reports

`GET /api/reports/cost?from=YYYY-MM-DD&to=YYYY-MM-DD` returns:

```json
{
  "totals":   { "cost": 0, "revenue": 0, "margin": 0 },
  "by_day":   [ { "date": "...", "cost": 0, "revenue": 0, "margin": 0 } ],
  "by_product":[ { "product": "...", "quantity": 0, "cost": 0, "revenue": 0, "margin": 0 } ],
  "by_category":[ { "category": "...", "cost": 0, "revenue": 0, "margin": 0 } ]
}
```

- `revenue = Σ line_revenue`, `cost = Σ line_cost`, `margin = revenue − cost` (NUMERIC arithmetic).
- Only orders with status ≠ `cancelled` count toward reports (delivered/preparing/ready/received included); the filter rule is documented in the UI and asserted by tests.
- Empty range (`from > to`) → 422 with a clear message; the UI prevents it via quick ranges (today / last 7 days / last 30 days).
- CSV export uses RFC 4180 quoting, `Content-Type: text/csv; charset=utf-8`, `Content-Disposition: attachment`.

---

## 8. Frontend Design System

`:root` custom properties (single source of truth, checked by look-and-feel tests):

- **Palette**: brand `--brand: #e4572e` (paprika/tomato), secondary deep green `#1a3c34`, cream background `#fff8f0`, white surfaces, neutral grey scale, semantic `--success/--warning/--error`, dark scheme via `@media (prefers-color-scheme: dark)`.
- **Type**: system font stack, heavier weights for headings, fluid type scale.
- **Spacing**: 8px scale (`--space-1..8`). **Radii**: 12px cards, 999px pills. **Shadows**: soft layered. **Transitions**: 150–200ms, disabled under `prefers-reduced-motion`.
- **Layout**: max content width 1120px; responsive breakpoints at 720px (hamburger nav) and 360px min-width support.
- **Semantic class names everywhere**: `site-header`, `site-nav`, `hero`, `product-card`, `btn btn-primary`, `cart-drawer`, `badge`, `data-table`, `admin-sidebar`, `kpi-card`, `toast`, `skeleton`, `empty-state`, `error-state`. Every class used in markup or JS-built DOM is defined in the stylesheet (verified by tests).

Pages follow the mandatory look-and-feel spec: sticky translucent header with inline SVG logo and cart badge; hero + 3-step "How it works" strip + popular dishes on the home page; category chips, search, product grid with skeletons/empty/error states on the menu page; slide-in cart drawer (full page on mobile) persisted in `localStorage`; two-column checkout with time-slot selector; admin area with sidebar (top bar on mobile), KPI cards, zebra tables with sticky headers, status badges, SVG bar charts, CSV button, centered login card.

---

## 9. Security Checklist

- SQL injection: parameterized queries only; no string-built SQL.
- XSS: all server-rendered values HTML-escaped by the renderer; client code uses `textContent` (never `innerHTML` with user data).
- CSRF: token required on every mutating private request.
- Passwords: Argon2id; session and CSRF tokens are high-entropy random values generated with `rand`, and `SESSION_SECRET` acts as an HMAC pepper so a leaked value cannot be replayed elsewhere.
- Errors: no stack traces or SQL in responses; details go to structured logs.
- Body size limits on POST; timeouts on the HTTP server.

## 10. Configuration (environment variables)

| Variable | Default (dev) | Purpose |
|---|---|---|
| `DATABASE_URL` | `postgres://tapeo:tapeo@localhost:5432/tapeo` | Postgres connection |
| `LISTEN_ADDR` | `0.0.0.0:8080` | Bind address |
| `ADMIN_USERNAME` | `admin` | Seeded administrator user |
| `ADMIN_PASSWORD` | — (required for seeding) | Used to compute the Argon2 hash at seed time |
| `SESSION_SECRET` | — (required) | HMAC pepper: session/CSRF tokens are stored in the DB as `HMAC(SESSION_SECRET, token)` so a DB leak cannot be replayed; app refuses to start without it |
| `STATIC_PATH` | `./static` (image: `/app/static`) | Static files location |
| `MIGRATIONS_PATH` | `./migrations` (image: `/app/migrations`) | Migrations location |
| `RUST_LOG` | `info` | Log level |
| `COOKIE_SECURE` | `false` locally / `true` in compose | Secure cookie flag |

No secrets are committed; `.env.example` documents all of them.

## 11. Testing Plan

- `cargo test --test integration` starts the **real binary** on an ephemeral port against a **throwaway database** created by the harness (dropped afterwards), then exercises over HTTP: menu listing with seeded products; every order validation error; confirmation number; health; login success/failure; 303 landing on the administration menu; logout; anonymous rejection of all private routes; report math against known fixtures; empty/invalid date ranges; CSV headers/content; status changes; CSRF enforcement; XSS escaping; look-and-feel per page (valid HTML with title + viewport meta, every `<link>`/`<script src>`/`<img src>` returns 200 with correct Content-Type and non-empty body, design-token presence, landmarks, media queries). If a headless Chromium is available, screenshots of menu/cart/login/admin are taken and unstyled pages fail the test.
- `scripts/smoke-test.sh` runs the same critical path against a running `docker compose up` stack.

## 12. Docker

Multi-stage Dockerfile: `rust:slim` builder (cached dependency layer) → `debian:bookworm-slim` (or `gcr.io/distroless` if static linking holds) runtime, non-root user, copies the binary **plus `static/` and `migrations/`**, sets `STATIC_PATH`/`MIGRATIONS_PATH` defaults that work in the image, `EXPOSE 8080`, `HEALTHCHECK` curling `/health`. `docker-compose.yml` wires app + `postgres:16-alpine` with a named volume, `pg_isready` healthcheck and `depends_on: condition: service_healthy`.