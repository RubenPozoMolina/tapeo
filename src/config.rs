//! Application configuration
//! 
//! Reads configuration from environment variables with sensible defaults.
//! All sensitive values are loaded from environment variables only.

use std::env;

/// Application configuration loaded from environment variables
#[derive(Clone, Debug)]
pub struct Config {
    /// Database connection URL
    pub database_url: String,
    /// Address to bind the HTTP server
    pub listen_addr: String,
    /// Admin username for initial setup
    pub admin_username: String,
    /// Admin password for initial setup (hashed at runtime)
    pub admin_password: String,
    /// Secret key for session token generation
    pub session_secret: String,
    /// Logging level
    pub log_level: String,
    /// Environment mode
    pub node_env: String,
}

impl Config {
    /// Load configuration from environment variables
    /// 
    /// Uses dotenvy to load from .env file if available in development.
    pub fn load() -> Result<Self, ConfigError> {
        // Load .env file if it exists (development only)
        if env::var("NODE_ENV").unwrap_or_default() == "development" {
            let _ = dotenvy::dotenv();
        }

        let database_url = env::var("DATABASE_URL")
            .map_err(|_| ConfigError::MissingEnvVar("DATABASE_URL".to_string()))?;

        let listen_addr = env::var("LISTEN_ADDR")
            .unwrap_or_else(|_| "0.0.0.0:8080".to_string());

        let admin_username = env::var("ADMIN_USERNAME")
            .map_err(|_| ConfigError::MissingEnvVar("ADMIN_USERNAME".to_string()))?;

        let admin_password = env::var("ADMIN_PASSWORD")
            .map_err(|_| ConfigError::MissingEnvVar("ADMIN_PASSWORD".to_string()))?;

        let session_secret = env::var("SESSION_SECRET")
            .map_err(|_| ConfigError::MissingEnvVar("SESSION_SECRET".to_string()))?;

        let log_level = env::var("LOG_LEVEL")
            .unwrap_or_else(|_| "info".to_string());

        let node_env = env::var("NODE_ENV")
            .unwrap_or_else(|_| "development".to_string());

        Ok(Self {
            database_url,
            listen_addr,
            admin_username,
            admin_password,
            session_secret,
            log_level,
            node_env,
        })
    }

    /// Check if running in production mode
    pub fn is_production(&self) -> bool {
        self.node_env == "production"
    }
}

/// Configuration error types
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Missing required environment variable: {0}")]
    MissingEnvVar(String),

    #[error("Configuration error: {0}")]
    Other(String),
}
