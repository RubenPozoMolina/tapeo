//! Configuration loading from environment variables

use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub listen_addr: String,
    pub database_url: String,
    pub session_secret: Vec<u8>,
    pub session_duration_hours: i64,
    pub admin_username: String,
    pub admin_password: String,
    pub static_path: String,
    pub migration_path: String,
}

impl Config {
    /// Load configuration from environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        let listen_addr = env::var("TAPEO_LISTEN_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8080".to_string());

        let database_url = env::var("TAPEO_DATABASE_URL")
            .map_err(|_| ConfigError::MissingVariable("TAPEO_DATABASE_URL".to_string()))?;

        let session_secret = env::var("TAPEO_SESSION_SECRET")
            .map(|s| s.into_bytes())
            .map_err(|_| ConfigError::MissingVariable("TAPEO_SESSION_SECRET".to_string()))?;

        if session_secret.len() < 32 {
            return Err(ConfigError::InvalidSessionSecret(
                "Session secret must be at least 32 characters".to_string(),
            ));
        }

        let admin_username = env::var("TAPEO_ADMIN_USERNAME")
            .map_err(|_| ConfigError::MissingVariable("TAPEO_ADMIN_USERNAME".to_string()))?;

        let admin_password = env::var("TAPEO_ADMIN_PASSWORD")
            .map_err(|_| ConfigError::MissingVariable("TAPEO_ADMIN_PASSWORD".to_string()))?;

        let session_duration_hours = env::var("TAPEO_SESSION_DURATION_HOURS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(24);

        let static_path = env::var("TAPEO_STATIC_PATH")
            .unwrap_or_else(|_| "static".to_string());

        let migration_path = env::var("TAPEO_MIGRATION_PATH")
            .unwrap_or_else(|_| "migrations".to_string());

        Ok(Self {
            listen_addr,
            database_url,
            session_secret,
            session_duration_hours,
            admin_username,
            admin_password,
            static_path,
            migration_path,
        })
    }
}

#[derive(Debug, Clone)]
pub enum ConfigError {
    MissingVariable(String),
    InvalidSessionSecret(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::MissingVariable(name) => write!(f, "Missing required environment variable: {}", name),
            ConfigError::InvalidSessionSecret(msg) => write!(f, "Invalid session secret: {}", msg),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Load configuration from environment variables (helper function).
pub fn load_from_env() -> Result<Config, ConfigError> {
    Config::from_env()
}
