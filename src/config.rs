//! Configuration module for loading and validating environment variables.
//!
//! All configuration is sourced from environment variables as required by the specification.
//! No secrets or sensitive data should be committed to the repository.

use std::env;

use base64::Engine;
use thiserror::Error;

/// Configuration errors
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Missing required environment variable: {0}")]
    MissingEnvVar(String),

    #[error("Invalid value for {0}: {1}")]
    InvalidValue(String, String),

    #[error("Invalid listen address: {0}")]
    InvalidListenAddress(String),
}

/// Application configuration
#[derive(Clone, Debug)]
pub struct Config {
    /// Database connection string
    pub database_url: String,

    /// Server listen address
    pub listen_address: String,

    /// Initial admin username
    pub admin_username: String,

    /// Initial admin password (used only for seeding)
    pub admin_password: String,

    /// Session secret for cookie signing (32 bytes, base64 encoded)
    pub session_secret: [u8; 32],
}

impl Config {
    /// Load configuration from environment variables
    pub fn load() -> Result<Self, ConfigError> {
        // Load database URL
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| ConfigError::MissingEnvVar("DATABASE_URL".to_string()))?;

        // Load listen address (with default)
        let listen_address = env::var("BIND_ADDRESS").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
        
        // Validate listen address format
        if !listen_address.contains(':') {
            return Err(ConfigError::InvalidListenAddress(
                "Must be in format host:port (e.g., 0.0.0.0:8080)".to_string(),
            ));
        }

        // Load admin credentials
        let admin_username = env::var("ADMIN_USERNAME")
            .map_err(|_| ConfigError::MissingEnvVar("ADMIN_USERNAME".to_string()))?;

        if admin_username.is_empty() {
            return Err(ConfigError::InvalidValue(
                "ADMIN_USERNAME".to_string(),
                "cannot be empty".to_string(),
            ));
        }

        let admin_password = env::var("ADMIN_PASSWORD")
            .map_err(|_| ConfigError::MissingEnvVar("ADMIN_PASSWORD".to_string()))?;

        if admin_password.is_empty() {
            return Err(ConfigError::InvalidValue(
                "ADMIN_PASSWORD".to_string(),
                "cannot be empty".to_string(),
            ));
        }

        // Load and validate session secret
        let session_secret_b64 = env::var("SESSION_SECRET")
            .map_err(|_| ConfigError::MissingEnvVar("SESSION_SECRET".to_string()))?;

        let session_secret = base64::engine::general_purpose::STANDARD
            .decode(&session_secret_b64)
            .map_err(|_| {
                ConfigError::InvalidValue(
                    "SESSION_SECRET".to_string(),
                    "must be valid base64".to_string(),
                )
            })?;

        if session_secret.len() != 32 {
            return Err(ConfigError::InvalidValue(
                "SESSION_SECRET".to_string(),
                "must decode to exactly 32 bytes".to_string(),
            ));
        }

        let mut session_secret_bytes = [0u8; 32];
        session_secret_bytes.copy_from_slice(&session_secret);

        Ok(Self {
            database_url,
            listen_address,
            admin_username,
            admin_password,
            session_secret: session_secret_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_missing_database_url() {
        std::env::remove_var("DATABASE_URL");
        let result = Config::load();
        assert!(matches!(result, Err(ConfigError::MissingEnvVar(_))));
    }

    #[test]
    fn test_valid_config() {
        use base64::Engine;
        use base64::engine::general_purpose::STANDARD;
        env::set_var("DATABASE_URL", "postgres://localhost/test");
        env::set_var("ADMIN_USERNAME", "admin");
        env::set_var("ADMIN_PASSWORD", "secret");
        env::set_var("SESSION_SECRET", STANDARD.encode([1u8; 32]));

        let result = Config::load();
        assert!(result.is_ok());
    }

    #[test]
    fn test_invalid_session_secret_length() {
        use base64::Engine;
        use base64::engine::general_purpose::STANDARD;
        env::set_var("DATABASE_URL", "postgres://localhost/test");
        env::set_var("ADMIN_USERNAME", "admin");
        env::set_var("ADMIN_PASSWORD", "secret");
        env::set_var("SESSION_SECRET", STANDARD.encode([1u8; 16]));

        let result = Config::load();
        assert!(matches!(result, Err(ConfigError::InvalidValue(_, _))));
    }
}
