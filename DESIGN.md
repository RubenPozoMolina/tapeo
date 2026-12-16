# Tapeo — Technical Design

Tapeo is a take-away food ordering web application:

- **Public area**: customers browse the menu, build a cart and place a pickup order — no registration.
- **Private area**: staff log in to view cost reports (totals, breakdowns by day / product / category) with CSV export, manage the order status workflow, and — **mandatory requirement** — maintain the menu itself (products and categories) without touching the database.

This document fixes the stack, the project structure and the main components. It is the contract for the implementation phase.

---

## 1. Technology Stack

### Backend (Rust, **no web framework**)

| Concern | Choice | Rationale |
|---|---|---|
| HTTP server | `tiny_http` (plain, synchronous worker threads) | Explicitly allowed low-level crate; not a framework. No actix/axum/rocket/warp/tide. |
| Async runtime | `tokio` (rt-multi-thread), used **only** for database access | The postgres driver is async; no `block_on` inside async code (see §3 bridge). |
| Postgres driver | `tokio-postgres` with `deadpool-postgres` connection pool | Parameterized queries only (`$1`, `$2`, …); no string-built SQL. |
| Money | `rust_decimal` | Exact arithmetic for costs, revenue, margins. Never floats for money. |
| Password hashing | `argon2` (Argon2id, m=64 MiB, t=3, p=4) | Spec requires argon2 or bcrypt; argon2 chosen. |
| Serialization | `serde` + `serde_json` | JSON endpoints and request bodies. |
| Config | manual env parsing + `dotenvy` for local dev only | Env vars only; no config file in production. |
| Logging | `tracing` + `tracing-subscriber` (JSON output) | Structured logging; no `println!` for diagnostics. |
| Time | `chrono` | Pickup-time validation, report date ranges. |
| Random | `rand` + `hex` | Session tokens, CSRF tokens, order numbers. |

### Frontend (no frameworks, no bundler, no CDN)

| Concern | Choice |
|---|---|
| Pages | Server-rendered HTML templates kept as **files** (`templates/`), rendered by a tiny in-house renderer (simple `{{placeholder}}` substitution with automatic HTML escaping). Markup never lives in long Rust strings. |
| Data | `fetch()` against JSON `/api/*` endpoints for dynamic parts (menu grid, admin tables, reports). |
| Styling | Plain CSS with `:root` custom properties (design system), one stylesheet per area plus a shared base. |
| Scripts | Plain ES6 scripts served from `static/js/`. |
| Cart state | `localStorage` (survives reloads; synced to server only at checkout). |
| Fonts/icons | System font stack; inline SVG icons and CSS gradients only. |

### Database

PostgreSQL 15+. Versioned SQL migrations in `migrations/`, applied automatically on startup in filename order, tracked in a `schema_migrations` table, each migration run inside a transaction.

### Testing

- Unit tests (`#[cfg(test)]` in source): validators, escaping, CSV quoting, order-number generation, cost math.
- Integration tests in `tests/` talking to the **real server over HTTP** against a **real PostgreSQL** (throwaway database per run). Run with `cargo test --test integration`.
- `scripts/smoke-test.sh` for end-to-end verification of a running stack.
- Look-and-feel tests per page (valid HTML, assets 200, design tokens, landmarks, responsive media queries) — part of the integration suite. If headless Chromium exists in the environment, `scripts/verify-ui.js` additionally takes screenshots and fails on unstyled pages.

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
├── Dockerfile                  # multi-stage: cargo build → slim runtime
├── docker-compose.yml          # app + postgres with volume & healthchecks
├── migrations/
│   ├── 001_create_schema.sql    # schema: orders, order_items, users, categories,
│   │                            #   products (incl. archived_at), audit_log, schema_migrations
│   ├── 002_seed_menu.sql        # sample categories and products with unit_cost + sale_price
│   ├── 003_seed_admin.sql       # initial administrator (argon2 hash from env placeholder)
│   └── 004_menu_management.sql  # display_order / archive support for menu management
├── src/
│   ├── main.rs                 # entry: load config → init logging → run server
│   ├── lib.rs                  # library root shared with the integration tests
│   ├── config.rs               # Config::from_env() — every env var, validated
│   ├── error.rs                # AppError enum → HTTP status mapping
│   ├── logging.rs              # tracing subscriber setup
│   ├── runtime.rs              # tokio runtime bridge: sync wrappers run block_on from
│   │                           #   tiny_http worker threads (never inside async code)
│   ├── server.rs               # wires config, pool, router; tiny_http server loop
│   ├── router.rs               # static route table (method + path segments), static files,
│   │                           #   error rendering, catch_unwind around every handler
│   ├── handlers_public.rs      # home, menu page, /api/menu, checkout, confirmation
│   ├── handlers_admin.rs       # login/logout, /admin menu, dashboard, orders, reports
│   ├── handlers_products.rs    # product & category management CRUD (private)
│   ├── repository.rs           # all SQL access (deadpool pool, parameterized queries only)
│   ├── model.rs                # domain structs + serde + DB row mapping
│   ├── service.rs              # order placement and cost-report business logic
│   ├── validation.rs           # order/product/category validation, field-by-field errors
│   ├── session.rs              # in-memory session store (token → user, 12h TTL)
│   ├── security.rs             # argon2id hash/verify, token generation, HTML escaping
│   ├── template.rs             # file-based {{key}} template engine (values pre-escaped)
│   └── web.rs                  # request/response helpers: JSON, redirects, cookies, queries
├── templates/
│   ├── home.html               # hero, how-it-works, popular dishes, footer
│   ├── menu.html               # category chips, search, product grid, checkout form + summary
│   ├── confirmation.html       # order number, items, pickup details
│   ├── login.html              # centered card, error alert
│   ├── admin-menu.html         # administration landing menu (post-login destination)
│   ├── dashboard.html          # KPI cards
│   ├── orders.html             # orders table with per-row status management
│   ├── reports.html            # date range picker, totals, by-day table, bar charts, CSV link
│   ├── products.html           # product management: toolbar, data table, modal form
│   └── categories.html         # category management: list, rename, reorder, hide, delete
├── static/
│   ├── css/
│   │   ├── base.css            # :root design tokens, reset, typography, media queries
│   │   ├── public.css          # public area components
│   │   └── admin.css           # private area components
│   ├── js/
│   │   ├── common.js           # money formatting, escaping, toasts, nav toggle
│   │   ├── cart.js             # localStorage cart, drawer, summary
│   │   ├── home.js             # home page behaviour (chips/nav polish)
│   │   ├── menu.js             # fetch /api/menu, filter, search, add-to-cart, checkout
│   │   ├── products.js         # product CRUD table: search/filter/sort/page, modal form,
│   │   │                       #   quick availability toggle, archive/restore, confirm dialogs
│   │   ├── categories.js       # category management UI
│   │   └── admin.js            # status updates, reports rendering, CSV export
│   └── img/                    # inline SVG assets (icons rendered inline in templates)
├── tests/
│   ├── integration.rs          # spawns the real binary against a throwaway PostgreSQL DB,
│   │                           #   exercises the full HTTP surface end to end
│   ├── menu_management.rs      # product & category management integration tests
│   ├── dialogs.rs              # private-area dialog behaviour tests (browser when available,
│   │                           markup/CSS/JS checks otherwise)
│   └── unit.rs                 # pure-function unit tests
└── scripts/
    ├── smoke-test.sh           # end-to-end check against a running deployment
    ├── audit-ui.sh             # checks every class used in markup exists in the CSS
    ├── verify-ui.js            # optional headless-Chromium screenshot check
    ├── browser-flow-test.js    # headless-Chromium cart flow (menu → order confirmation),
    │                           #   used by tests/dialogs.rs and the suite when a browser exists
    ├── dialog-browser-test.js  # headless-Chromium dialog behaviour (close on load, Escape,
    │                           #   backdrop, one-at-a-time), used by tests/dialogs.rs
    └── dev-server.sh           # local development helper
```

---

## 3. HTTP Layer Design (no framework)

`tiny_http::Server::http(addr)` in `main.rs`; each request is served by a worker thread. **No `block_on` inside async code**: the process owns a single tokio multi-thread runtime (created at startup, stored in an `Arc`); synchronous handlers run on tiny_http's own threads and obtain DB futures through `runtime.block_on(...)` — the calling thread is *not* inside the runtime, which is the standard bridge. No handler ever waits on a runtime it is itself blocking.

### Routing

A static route table: `(method, path-pattern) → handler`. Path patterns support a few simple segments (e.g. `/order/{number}`, `/admin/orders/{id}/status`). Unknown paths → 404 HTML or JSON depending on `Accept`.

### Request pipeline

1. Parse request (path, query, headers, cookies, body with size limit).
2. Structured access log entry (tracing JSON).
3. Middleware for private routes: session cookie → user; mutating methods also CSRF-checked; product/category changes additionally audited (§7).
4. Handler returns `Result<Response, AppError>`; `AppError` maps to 400/401/403/404/422/500 with JSON body for `/api/*` and styled HTML error page otherwise. Handlers must never panic: `catch_unwind` as a last-resort guard that logs and returns 500.

### Endpoints

**Public**

| Method | Path | Purpose |
|---|---|---|
| GET | `/` | Home landing |
| GET | `/menu` | Menu page (only non-archived, visible products) |
| GET | `/api/menu` | Menu JSON grouped by category |
| POST | `/api/orders` | Create order (server-side validation) |
| GET | `/order/{number}` | Confirmation page |
| GET | `/health` | Health check (DB ping) |
| GET | `/static/*` | CSS/JS/SVG assets with correct Content-Type |

**Private — orders, reports, dashboard** (session cookie required; mutating ops also CSRF-checked)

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
| GET | `/api/reports/cost/csv?from=&to=` | CSV export of the cost report (RFC 4180, attachment) |

**Private — product & category management** (session required; CSRF on every change; audited)

| Method | Path | Purpose |
|---|---|---|
| GET | `/admin/products` | Product management page (toolbar + table + modal form) |
| GET | `/api/products` | JSON list: `?q=&category_id=&availability=&sort=&dir=&page=&per_page=` (+`include_archived=1`) |
| POST | `/api/products` | Create product |
| PUT | `/api/products/{id}` | Update product (incl. availability toggle, display order) |
| PATCH | `/api/products/{id}/availability` | Quick toggle (immediate effect on public menu) |
| DELETE | `/api/products/{id}` | Delete → hard delete only if no order references it, otherwise **archive** (200 with `{"action":"archived"}`) |
| POST | `/api/products/{id}/restore` | Restore an archived product |
| GET | `/admin/categories` | Category management page |
| POST | `/api/categories` | Create category |
| PUT | `/api/categories/{id}` | Rename / reorder / show-hide |
| DELETE | `/api/categories/{id}` | Delete — **409 if any product references it** |

Anonymous access to any private page → 303 to `/admin/login`; private API without session → 401 JSON; CSRF failures → 403 JSON. All covered by tests.

---

## 4. Database Schema

```sql
categories(id, name UNIQUE, display_order,
           hidden BOOLEAN DEFAULT false)              -- hidden: removed from public menu &
                                                       -- selects, but products keep referencing it
products(id, category_id FK, name, description,
         unit_cost NUMERIC(10,2) CHECK >= 0,
         sale_price NUMERIC(10,2) CHECK >= 0,
         available BOOLEAN DEFAULT true, display_order,
         archived_at TIMESTAMPTZ NULL)               -- NULL = active; soft delete marker
orders(id, order_number UNIQUE, customer_name, customer_phone,
       pickup_time TIMESTAMPTZ, notes,
       status VARCHAR CHECK IN ('received','preparing','ready','delivered','cancelled'),
       created_at TIMESTAMPTZ DEFAULT now())
order_items(id, order_id FK CASCADE, product_id FK, quantity INT CHECK > 0,
            unit_cost, unit_price,                    -- snapshot at order time
            line_cost, line_revenue)
users(id, username UNIQUE, password_hash TEXT, role CHECK IN ('admin','staff'))
audit_log(id, ts TIMESTAMPTZ DEFAULT now(), username, action, entity,
          entity_id, detail JSONB)                    -- every product/category mutation
schema_migrations(version INT PRIMARY KEY, applied_at)
```

Key decisions:

- **Order items snapshot cost and price** at purchase time, so historical reports stay correct even if the menu changes later. Changing a product price never alters old reports (asserted by tests).
- **Archived products are soft-deleted** (`archived_at`): hidden from the public menu, hidden from the product list by default, reachable via the Archived filter and the Restore action. A product with no orders can be hard-deleted; a product referenced by `order_items` is archived instead — this is enforced in `repository.rs` and covered by tests.
- **Categories**: hide = `hidden=true` (products disappear from the public menu); delete only allowed when zero products reference it (409 otherwise). Reorder via `display_order`.
- **Session tokens kept in memory** with a 12h TTL — a restart clears sessions, an acceptable trade-off at this scale that keeps the schema minimal.
- Indexes on `orders(created_at)`, `orders(status)`, `products(category_id, available)` and a partial index on `products.archived_at IS NULL`.
- All queries parameterized; no SQL string concatenation anywhere (enforced in review + tests).

### Seed data

Migration `002_seed_menu.sql` inserts sample categories (Starters, Mains, Drinks) and products with unit costs and sale prices. `003_seed_admin.sql` creates the initial administrator; the migration runner substitutes `{{ADMIN_USERNAME}}` / `{{ADMIN_PASSWORD_HASH}}` placeholders before execution (the argon2 hash is computed in Rust at startup from `ADMIN_PASSWORD`, never stored in the repo).

---

## 5. Authentication, Sessions, CSRF

1. **Login**: verify Argon2id hash → create an in-memory session (12h TTL).
2. **Cookie**: `tapeo_session=<token>; HttpOnly; SameSite=Strict; Path=/` (`Secure` toggleable via `COOKIE_SECURE=1`).
3. **CSRF**: a per-session token embedded as a hidden `_csrf` field / `X-CSRF-Token` header in every private mutating request; verified on all of them (orders status changes, product and category changes).
4. **Logout**: drop the session, clear the cookie, 303 to `/admin/login?logged_out=1` (a banner confirms the logout on the form).
5. Failed login: re-render the login form with a generic error message (no user enumeration).

---

## 6. Validation (server-side, authoritative)

**Orders** (`validation.rs`), errors returned field-by-field (HTTP 422 JSON `{errors: {field: message}}`):

| Rule | Error |
|---|---|
| Product ids exist, are active and available | `product unavailable` |
| quantity ≥ 1 and ≤ 100 per line | `invalid quantity` |
| customer name non-empty, ≤ 200 chars | `invalid name` |
| phone matches loose digits pattern (7–15 digits) | `invalid phone` |
| pickup time parses and is strictly in the future (within 30 days) | `pickup time must be in the future` |
| notes ≤ 1000 chars | `notes too long` |

**Products** (same 422 shape, one message per field, shown inline by the admin UI):

| Rule | Error |
|---|---|
| name non-empty, ≤ 200 chars, unique among non-archived products (case-insensitive) | `name required / duplicate` |
| category exists and is not deleted | `unknown category` |
| unit_cost non-negative decimal, 2 digits max | `invalid cost` |
| sale_price non-negative decimal, 2 digits max | `invalid price` |
| display_order integer | `invalid order` |

**Categories**: name non-empty and unique; delete rejected with 409 when products reference the category.

Prices/costs are never taken from the client for order totals — they are computed from DB values at order time.

---

## 7. Product / Category Management (private, mandatory)

- **Products page** (`/admin/products`): data table with toolbar — search by name, category filter, availability filter (incl. **Archived**), sortable columns (name, category, cost, price, margin), pagination. Rows show name, category, unit cost, sale price, margin, availability badge, and icon actions: Edit (modal form), Enable/Disable (quick availability toggle — immediate effect on the public menu, no server restart), Delete.
- **Delete semantics**: confirmation dialog first; server hard-deletes only when the product appears in no order, otherwise archives it (`archived_at = now()`), and the UI toasts which happened. Archived products are excluded from the public menu and from the default list; **Restore** reactivates them.
- **Modal form** for create/edit with inline per-field errors, availability toggle and display order.
- **Categories page** (`/admin/categories`): create, rename, reorder (drag or up/down), hide/show, delete only when empty (409 surfaced as an error toast).
- **Audit**: every product/category mutation appends to `audit_log` (username, action, entity, entity_id, JSON detail) — written by `repository.rs` on the same transaction as the change — the "logged with the user who made it" requirement.
- All changes validated server-side, CSRF-protected, restricted to authenticated users.

---

## 8. Reports

`GET /api/reports/cost?from=YYYY-MM-DD&to=YYYY-MM-DD` returns:

```json
{
  "totals":   { "cost": 0, "revenue": 0, "margin": 0 },
  "by_day":   [ { "date": "...", "cost": 0, "revenue": 0, "margin": 0 } ],
  "by_product":[ { "product": "...", "quantity": 0, "cost": 0, "revenue": 0, "margin": 0 } ],
  "by_category":[ { "category": "...", "cost": 0, "revenue": 0, "margin": 0 } ]
}
```

- `revenue = Σ line_revenue`, `cost = Σ line_cost`, `margin = revenue − cost` (NUMERIC arithmetic). Because `order_items` snapshot cost/price, reports are unaffected by later menu edits (including archive/restore and price changes).
- Only orders with status ≠ `cancelled` count toward reports; the rule is documented in the UI and asserted by tests.
- Empty range (`from > to`) → 422 with a clear message; the UI offers quick ranges (today / last 7 days / last 30 days) and validates on submit.
- CSV export uses RFC 4180 quoting, `Content-Type: text/csv; charset=utf-8`, `Content-Disposition: attachment`. Every report view (totals, by day, by product) is downloadable.

---

## 9. Frontend Design System

`:root` custom properties (single source of truth, checked by look-and-feel tests):

- **Palette**: brand `--brand: #e4572e` (paprika/tomato), secondary deep green `#1a3c34`, cream background `#fff8f0`, white surfaces, neutral grey scale, semantic `--success/--warning/--error`, dark scheme via `@media (prefers-color-scheme: dark)`.
- **Type**: system font stack, heavier weights for headings, fluid type scale.
- **Spacing**: 8px scale (`--space-1..8`). **Radii**: 12px cards, 999px pills. **Shadows**: soft layered. **Transitions**: 150–200ms, disabled under `prefers-reduced-motion`.
- **Layout**: max content width 1120px; breakpoints at 720px (hamburger nav; sidebar collapses to a top bar) and usable from 360px.
- **Semantic class names everywhere**: `site-header`, `site-nav`, `hero`, `product-card`, `btn btn-primary`, `cart-drawer`, `badge`, `data-table`, `admin-sidebar`, `kpi-card`, `toast`, `skeleton`, `empty-state`, `error-state`, `modal`, `chip`, `stepper`. Every class used in markup or JS-built DOM is defined in the stylesheet (verified by `scripts/audit-ui.sh` + tests).

Pages follow the mandatory look-and-feel spec: sticky translucent header with inline SVG logo and cart badge; hero + 3-step "How it works" strip + popular dishes on the home page; category chips, search, product grid with skeletons/empty/error states on the menu page; slide-in cart drawer (full page on mobile) persisted in `localStorage`; two-column checkout with time-slot selector and inline blur/submit validation; admin area with sidebar, KPI cards, zebra tables with sticky headers, status badges, SVG bar charts, CSV button, centered login card with brand and error alert.

---

## 10. Security Checklist

- SQL injection: parameterized queries only; no string-built SQL.
- XSS: all server-rendered values HTML-escaped by the renderer; client code uses `textContent` (never `innerHTML` with user data).
- CSRF: token required on every mutating private request (orders, products, categories).
- Passwords: Argon2id; session and CSRF tokens are high-entropy random values from `rand`, and `SESSION_SECRET` acts as an HMAC pepper so a leaked value cannot be replayed elsewhere.
- Errors: no stack traces or SQL in responses; details go to structured logs.
- Body size limits on POST; timeouts on the HTTP server.

## 11. Configuration (environment variables)

| Variable | Default (dev) | Purpose |
|---|---|---|
| `DATABASE_URL` | `postgresql://tapeo:tapeo@localhost:5432/tapeo` | Postgres connection |
| `HOST` / `PORT` or `LISTEN_ADDR` | `0.0.0.0` / `8080` | Bind address (`LISTEN_ADDR=host:port` wins if set) |
| `ADMIN_USERNAME` | `admin` | Seeded administrator user |
| `ADMIN_PASSWORD` | — (required for seeding) | Used to compute the Argon2 hash at seed time |
| `SESSION_SECRET` | — (required) | HMAC pepper for session/CSRF tokens; app refuses to start without it |
| `STATIC_PATH` | `static` (image: `/app/static`) | Static files location |
| `MIGRATIONS_PATH` | `migrations` (image: `/app/migrations`) | Migrations location |
| `TEMPLATES_PATH` | `templates` (image: `/app/templates`) | Template files location |
| `RUST_LOG` | `info` | Log level |
| `COOKIE_SECURE` | `false` locally / `true` in compose | Secure cookie flag |

No secrets are committed; `.env.example` documents all of them.

## 12. Testing Plan

- `cargo test --test integration` starts the **real binary** on an ephemeral port against a **throwaway database** created by the harness, then exercises over HTTP:
  - menu listing grouped by category with seeded products; availability and prices;
  - cart-to-order flow and **every** order validation error (unknown/unavailable product, zero/negative quantity, empty name, invalid phone, past pickup time); confirmation number; health check;
  - login correct/wrong; **303 landing on the administration menu**; logout; anonymous rejection of every private page and API (303 / 401 / 403);
  - cost report math against known fixtures (totals, by day, by product), empty and invalid date ranges, CSV headers/content;
  - orders list and status change;
  - product management: create → visible in public menu; edit price → new price public, **old orders keep their price**; availability toggle → unavailable publicly and rejected by order validation; every product-form validation error; delete of a product without orders; archive-instead-of-delete for a product with orders, plus restore;
  - categories: create, rename, hide, delete only when empty (409), anonymous rejection, CSRF required on every change; XSS escaping of user-supplied text;
  - look-and-feel per page: valid HTML with title + viewport meta; every `<link>`/`<script src>`/`<img src>` returns 200 with correct Content-Type and non-empty body; design tokens and used classes present in CSS; landmarks (header/brand/nav, main, footer); Staff link on public pages; empty/loading/error state elements; media queries present.
- Optional headless-Chromium screenshots (menu, cart, login, admin) via `scripts/verify-ui.js`; failure when a page is unstyled. Skipped gracefully when no browser exists.
- `scripts/smoke-test.sh` runs the same critical path against a running `docker compose up` stack.

## 13. Docker

Multi-stage Dockerfile: `rust:slim` builder (cached dependency layer) → `debian:bookworm-slim` runtime, non-root user, copies the binary **plus `static/` and `migrations/`**, sets `STATIC_PATH`/`MIGRATIONS_PATH` defaults that work in the image (never relative to the build directory), `EXPOSE 8080`, `HEALTHCHECK` hitting `/health`. `docker-compose.yml` wires app + `postgres:16-alpine` with a named volume, `pg_isready` healthcheck and `depends_on: condition: service_healthy`.