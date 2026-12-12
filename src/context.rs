//! Application context and shared state.
//!
//! This module defines the application state that is shared between handlers.

use r2d2::Pool;
use r2d2_postgres::PostgresConnectionManager;
use std::str::FromStr;
use tokio_postgres::NoTls;

use crate::config::Config;

/// Type alias for the connection pool
pub type DbPool = Pool<PostgresConnectionManager<NoTls>>;

/// Application state shared across all handlers.
///
/// This is stored in an Arc for thread-safe sharing between request handlers.
#[derive(Clone)]
pub struct AppState {
    /// PostgreSQL connection pool
    pub db_pool: DbPool,

    /// Application configuration
    pub config: Config,

    /// Session secret for signing cookies (not public, used internally)
    pub(super) session_secret: [u8; 32],
}

impl AppState {
    /// Create a new application state with the given configuration.
    ///
    /// This initializes the database connection pool and validates the connection.
    pub fn new(config: Config) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        // Create database connection manager
        let manager = PostgresConnectionManager::new(
            postgres::Config::from_str(&config.database_url)?,
            NoTls,
        );

        // Build connection pool
        let pool = Pool::builder()
            .max_size(10)
            .build(manager)?;

        // Test the connection
        {
            let mut conn = pool.get()?;
            let query = "SELECT 1::int";
            conn.execute(query, &[])?;
        }

        let session_secret = config.session_secret;
        Ok(Self {
            db_pool: pool,
            config,
            session_secret,
        })
    }
}
