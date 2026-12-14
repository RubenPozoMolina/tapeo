//! Application initialization and lifecycle.

use crate::auth;
use crate::config::Config;
use crate::db;
use crate::error::AppError;
use crate::http::{HttpServer, HandlerState};
use crate::session::SessionManager;
use tracing::info;

/// Main application struct holding all resources.
pub struct Application {
    server: HttpServer,
}

impl Application {
    /// Initialize the application.
    pub fn new(config: Config) -> Result<Self, Box<dyn std::error::Error>> {
        info!("Initializing application");

        // Create database pool
        let pool = db::create_pool(&config.database_url);

        // Get a client for migrations
        let runtime = tokio::runtime::Runtime::new()?;
        let client = runtime.block_on(pool.get())?;

        // Hash admin password
        let password_hash = auth::hash_password(&config.admin_password).map_err(|_| AppError::InternalError)?;

        // Run migrations
        db::run_migrations(&client, &config.migration_path, &config.admin_username, &password_hash)?;

        info!("Migrations complete");

        // Create session manager
        let session_manager = SessionManager::new(
            config.session_secret.clone(),
            config.session_duration_hours,
        );

        // Create handler state
        let state = HandlerState::new(pool, session_manager, config.clone());

        // Create HTTP server
        let server = HttpServer::new(&config.listen_addr, state)?;

        info!("Application ready");

        Ok(Self { server })
    }

    /// Run the application (blocking).
    pub fn run(self) -> ! {
        self.server.run()
    }
}
