# Tapeo

Take-away food ordering web application: a public storefront for browsing the
menu and placing pickup orders, plus a private staff area with order management
and cost/revenue reports.

## Features

**Public area** (no login required)
- Browse the menu by category, with search and stock availability
- Cart stored locally in the browser, order summary and checkout form
- Checkout with customer name, phone, pickup time slot and notes
- Server-side validation with per-field error messages
- Order confirmation page with a unique order number (`T-XXXXXX`)

**Private area** (staff)
- Argon2id password authentication with session cookies and CSRF protection
- Orders list with status management
- Product management: list with search, filters and sorting, create, edit,
  enable/disable, delete (products referenced by orders are archived instead
  of removed)
- Category management: list, create, rename, hide/show, delete (blocked while
  products still reference the category)
- Cost report with totals, breakdown by day, by product and by category
- CSV export of the cost report

## Technology stack

- **Backend**: Rust, built on the standard library plus low-level crates only —
  [`tiny_http`](https://crates.io/crates/tiny_http) for the HTTP server, a
  shared [tokio](https://crates.io/crates/tokio) runtime for async database
  work, [tokio-postgres](https://crates.io/crates/tokio-postgres) +
  [deadpool-postgres](https://crates.io/crates/deadpool-postgres) for the
  database, [argon2](https://crates.io/crates/argon2) for password hashing.
  No web framework.
- **Database**: PostgreSQL, with versioned SQL migrations applied at startup.
- **Frontend**: plain HTML, CSS and JavaScript — no frameworks, no bundlers,
  no CDNs. Design tokens live in CSS custom properties.
- **Deployment**: multi-stage Docker build running as a non-root user, with a
  Docker Compose file for one-command deployment.

## Quick start (Docker Compose)

```bash
docker compose up -d --build
```

Then open <http://localhost:8180>.

The first start creates the schema, seeds the menu with sample products and
creates the initial administrator account:

| Setting          | Value              |
|------------------|--------------------|
| Username         | `admin`            |
| Password         | `tapeo-admin-2024` |

(These come from `.env.example`; change them there before deploying.)

Run the end-to-end smoke test against the running deployment:

```bash
./scripts/smoke-test.sh
```

The script reads the published port and admin credentials from
`.env.example`/`docker-compose.yml` (override with `BASE_URL`,
`ADMIN_USERNAME` or `ADMIN_PASSWORD`), waits for `/health` with a bounded
retry loop, then exercises every user-facing flow with real requests: public
pages, the seeded menu (verified against the real database seed), order
creation, the confirmation page, order validation errors, admin login
(including a wrong password), every private page, product management
(create/edit/disable/delete, visibility in the public menu), category
management (create/rename/hide/delete, validation, CSRF), cost reports
(JSON and CSV), logout, anonymous rejection of protected pages and APIs,
the `[hidden] { display: none !important; }` rule that keeps dialogs closed,
and a per-page look-and-feel contract: every `<link>`, `<script>` and `<img>`
referenced by every page must answer 200 with a non-empty body and a suitable
Content-Type, HTML pages must be served as `text/html`, and every class used
in the markup must have a CSS selector. It prints one line per check and
exits non-zero if any check fails.

Stop and remove everything (including the database volume):

```bash
docker compose down -v
```

## Configuration

All configuration is via environment variables. See `.env.example` for a fully
commented template; `docker-compose.yml` ships working defaults.

| Variable          | Default                                | Purpose                                  |
|-------------------|------------------------------------------|--------------------------------------------|
| `LISTEN_ADDR`     | `0.0.0.0:8080`                           | Address the HTTP server binds to             |
| `DATABASE_URL`    | `postgresql://tapeo:tapeo@localhost:5432/tapeo` | PostgreSQL connection string      |
| `SESSION_SECRET`  | —                                          | Secret for session handling (change it!)     |
| `COOKIE_SECURE`   | `0`                                        | Set to `1` to mark session cookies Secure    |
| `ADMIN_USERNAME`  | `admin`                                    | Initial administrator username (first boot)  |
| `ADMIN_PASSWORD`  | `tapeo-admin-2024`                         | Initial administrator password (first boot)  |
| `STATIC_PATH`     | `static`                                   | Directory with static assets                 |
| `MIGRATIONS_PATH` | `migrations`                               | Directory with numbered SQL migrations        |
| `TEMPLATES_PATH`  | `templates`                                | Directory with HTML templates                 |
| `RUST_LOG`        | `info`                                     | Log level (`trace`…`error`)                  |

## Local development (without Docker)

Requirements: Rust 1.70+ and PostgreSQL 14+.

```bash
# start a local database
docker run -d --name tapeo-db -e POSTGRES_USER=tapeo -e POSTGRES_PASSWORD=tapeo \
  -e POSTGRES_DB=tapeo -p 5432:5432 postgres:16-alpine

# build and run the app
export DATABASE_URL='postgresql://tapeo:tapeo@localhost:5432/tapeo?sslmode=disable'
export SESSION_SECRET=dev-secret-value-please-change
export ADMIN_USERNAME=admin ADMIN_PASSWORD=tapeo-admin-2024
export LISTEN_ADDR=127.0.0.1:8080
cargo run
```

The server applies pending migrations on startup and seeds the initial admin
user on the first boot.

## Tests

Unit tests (no database required):

```bash
cargo test --lib          # in-module unit tests (validation, sessions, parsing)
cargo test --test unit    # pure helper tests: query/form parsing, cookies, escaping, argon2, sessions, date parsing
```

Integration tests spin the real server binary against a real PostgreSQL
instance and exercise the HTTP API end to end:

```bash
docker run -d --name tapeo-test-db -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres \
  -e POSTGRES_DB=postgres -p 55432:5432 postgres:16-alpine
# wait until it accepts connections, then:
TAPEO_TEST_DATABASE_URL='postgresql://postgres:postgres@localhost:55432/postgres' \
  cargo test --test integration          # orders, auth, reports
TAPEO_TEST_DATABASE_URL='postgresql://postgres:postgres@localhost:55432/postgres' \
  cargo test --test menu_management      # product & category management
docker rm -f tapeo-test-db
```

Each integration run creates a throwaway database and removes it afterwards.
Coverage includes: menu listing with the seeded products, every order
validation error (unknown/unavailable product, bad quantity, empty name,
invalid phone, past pickup time), order confirmation, health check, login
with correct/wrong credentials, 303 landing on the administration menu,
logout, anonymous rejection of every private page and API, cost report math
(totals, by day, by product, by category), malformed and empty date ranges,
CSV export headers and content, order status changes, CSRF enforcement,
SQL injection and XSS payloads, and a per-page look-and-feel contract
(title, viewport meta, every referenced asset answering 200 with the right
Content-Type, design tokens, landmarks, media queries).

The `menu_management` suite covers the administration area as thoroughly as
the public part: anonymous rejection of every management page and API
(303 redirects for pages, 401 for APIs), CSRF enforcement on every mutating
request, product form validation (missing name, invalid price, duplicate
name), create/edit/enable-disable/archive-restore lifecycles, that editing a
price never rewrites historical order snapshots, search/filter/sort/pagination
of the product list, the category lifecycle including delete-blocked-while-referenced
and the logged-out confirmation banner, and that management pages are fully
styled and escape user input.

Dialog and form behaviour tests:

```bash
TAPEO_TEST_DATABASE_URL='postgresql://postgres:postgres@localhost:55432/postgres' \
  cargo test --test dialogs
```

These assert the mandated browser contract on the markup, styles and scripts:
dialogs start closed (`hidden` attribute wins over `display:flex`), open on
demand, close via Cancel, close icon, backdrop and Escape, only one dialog is
ever open (no stacking), focus moves into the dialog when it opens and returns
to the trigger when it closes, and cart/form state survives a clean close.

Real-browser dialog test (headless Chrome required, otherwise it skips):

```bash
node scripts/dialog-browser-test.js
```

The script starts the compiled server against a throwaway database, logs in
over HTTP to obtain a session cookie, injects it into a headless Chrome
(via the DevTools protocol) and drives the real pages: every dialog starts
closed and opens on demand, Escape/Cancel/close-icon/backdrop all close it,
opening a second dialog never stacks, focus is trapped inside and restored to
the trigger afterwards, and the cart drawer behaves the same way. It exits
non-zero if any check fails and skips gracefully when no Chrome binary is
available.

Optional UI audits against a running stack:

```bash
./scripts/audit-ui.sh     # every class/id used by every page has a CSS rule
node scripts/verify-ui.js  # headless Chrome checks of rendered pages
```

Full end-to-end browser flow test (headless Chrome + `ws` module required):

```bash
npm install ws            # or: npm install -g ws
docker compose up -d      # the stack must be running on http://127.0.0.1:8180
node scripts/browser-flow-test.js
```

This drives a real headless Chrome through the DevTools protocol against a
running stack and clicks every interactive control, checking the visible
result: on the public side the cart drawer (open/close via icon, Escape and
backdrop), quantity steppers, remove, category chips, search, checkout inline
validation, a real order submission landing on the confirmation page, and the
mobile hamburger toggle; on the administration side login (wrong and correct),
product search/filter/sort/pagination, the product dialog (inline validation,
save, toast), availability toggle reflected in the public menu, delete confirm
(cancel keeps, confirm deletes), the full category lifecycle through the UI
(create, hide, re-show, delete), order status changes, the reports page with
its quick-range buttons, logout, and that private pages reject anonymous
access again. It also fails on any JavaScript console error. Exits non-zero
if any check fails.

## Project layout

```
src/          Rust backend (router, handlers, repository, services, templates)
templates/    Server-rendered HTML templates ({{key}} substitution engine)
static/       CSS and plain JavaScript frontend assets
migrations/   Numbered SQL migrations, applied in order at startup
tests/        Rust test suites: unit helpers, HTTP integration, admin management, dialog behaviour
scripts/      Smoke test, dialog browser test, UI audit and dev helpers
Dockerfile    Multi-stage build, non-root runtime image with health check
docker-compose.yml  App + PostgreSQL with volume, health checks and .env values
```

## License

MIT — see [LICENSE](LICENSE).