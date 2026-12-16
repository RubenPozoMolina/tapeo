//! HTTP server bootstrap: creates the tokio runtime, the database pool,
//! applies migrations and serves requests on tiny_http worker threads.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use tiny_http::Server;
use tracing::{info, warn};

use crate::config::Config;
use crate::error::AppError;
use crate::migrate::MigrationRunner;
use crate::repository::PostgresRepository;
use crate::router::{RouteContext, Router};
use crate::security;
use crate::service::{MenuService, OrderService, ReportService};
use crate::session::SessionStore;
use crate::template::TemplateEngine;

/// Shared, lock-free request counter exposed for diagnostics.
static REQUESTS_SERVED: AtomicU64 = AtomicU64::new(0);

/// Runs the application until the process is terminated.
pub fn run(config: Config) -> Result<(), AppError> {
    crate::runtime::init(num_cpus());
    crate::logging::init();

    // 1. Apply database migrations (admin password hashed here, never stored).
    let admin_password_hash = security::hash_password(&config.admin_password);
    let applied = crate::runtime::block_on(MigrationRunner::run_all(
        &config.database_url,
        &config.migrations_path,
        &config.admin_username,
        &admin_password_hash,
    ))?;
    info!(applied, "migrations complete");

    // 2. Build the dependency graph.
    let repository = PostgresRepository::new(&config.database_url)?;
    let context = RouteContext {
        repository: repository.clone(),
        order_service: OrderService::new(repository.clone()),
        report_service: ReportService::new(repository.clone()),
        menu_service: MenuService::new(repository.clone()),
        sessions: SessionStore::new(),
        templates: TemplateEngine::new(&config.templates_path),
        static_path: config.static_path.clone().into(),
        cookie_secure: config.cookie_secure,
    };
    let router = Router::new(context);

    // 3. Serve.
    let server = Server::http(&config.listen_address)
        .map_err(|e| AppError::Internal(format!("cannot bind {}: {}", config.listen_address, e)))?;
    info!(address = %config.listen_address, "tapeo listening");

    for mut request in server.incoming_requests() {
        let started = Instant::now();
        REQUESTS_SERVED.fetch_add(1, Ordering::Relaxed);

        let response = router.dispatch(&mut request);
        let elapsed_ms = started.elapsed().as_millis();
        log_request(&request, elapsed_ms);

        if let Err(e) = request.respond(response) {
            warn!(error = %e, "failed to send response");
        }
    }
    Ok(())
}

/// Logs one access-log line through the tracing facade.
fn log_request(request: &tiny_http::Request, elapsed_ms: u128) {
    let method = request.method().as_str().to_string();
    let url = request.url().to_string();
    tracing::info!(method, url, elapsed_ms, "request");
}

/// Number of CPU threads for the tokio runtime (at least 2).
fn num_cpus() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .max(2)
}