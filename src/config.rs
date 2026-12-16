//! Configuration loaded exclusively from environment variables.

use std::env;

/// Fully validated application configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// Address the HTTP server binds to, e.g. `0.0.0.0:8080`.
    pub listen_address: String,
    /// PostgreSQL connection URL.
    pub database_url: String,
    /// HMAC pepper used to hash session tokens before storing them.
    pub session_secret: String,
    /// Username of the initial administrator seeded by the migration step.
    pub admin_username: String,
    /// Password of the initial administrator; hashed at seed time, never stored.
    pub admin_password: String,
    /// Directory that contains `css/`, `js/` and `img/`.
    pub static_path: String,
    /// Directory that contains the numbered SQL migration files.
    pub migrations_path: String,
    /// Directory that contains the HTML template files.
    pub templates_path: String,
    /// Whether session cookies are flagged `Secure` (enable behind TLS).
    pub cookie_secure: bool,
}

impl Config {
    /// Loads configuration from the process environment and validates it.
    ///
    /// Missing or invalid values produce a descriptive error; the caller
    /// decides how to report it (see `main.rs`).
    pub fn from_env() -> Result<Self, String> {
        let host = env_or("HOST", "0.0.0.0");
        let port = env_or("PORT", "8080");
        let listen_address = match env::var("LISTEN_ADDR") {
            Ok(addr) if !addr.trim().is_empty() => addr,
            _ => format!("{}:{}", host, port),
        };
        if listen_address.trim().is_empty() {
            return Err("LISTEN_ADDR must not be empty".to_string());
        }

        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL is required (e.g. postgres://tapeo:tapeo@localhost:5432/tapeo)".to_string())?;
        if database_url.trim().is_empty() {
            return Err("DATABASE_URL must not be empty".to_string());
        }

        let session_secret = env::var("SESSION_SECRET")
            .map_err(|_| "SESSION_SECRET is required (use: openssl rand -hex 32)".to_string())?;
        if session_secret.trim().len() < 16 {
            return Err("SESSION_SECRET must be at least 16 characters".to_string());
        }

        let admin_username = env_or("ADMIN_USERNAME", "admin");
        let admin_password = env::var("ADMIN_PASSWORD")
            .map_err(|_| "ADMIN_PASSWORD is required for the initial administrator seeding".to_string())?;
        if admin_password.trim().is_empty() {
            return Err("ADMIN_PASSWORD must not be empty".to_string());
        }

        Ok(Self {
            listen_address,
            database_url,
            session_secret,
            admin_username,
            admin_password,
            static_path: env_or("STATIC_PATH", "static"),
            migrations_path: env_or("MIGRATIONS_PATH", "migrations"),
            templates_path: env_or("TEMPLATES_PATH", "templates"),
            cookie_secure: env_flag("COOKIE_SECURE", false),
        })
    }
}

fn env_or(key: &str, default: &str) -> String {
    match env::var(key) {
        Ok(value) if !value.trim().is_empty() => value,
        _ => default.to_string(),
    }
}

fn env_flag(key: &str, default: bool) -> bool {
    match env::var(key) {
        Ok(value) => matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        Err(_) => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, OnceLock};

    /// The process environment is global mutable state shared by every test
    /// thread in this binary. Mutating it from parallel tests races; these
    /// guards serialise every env-mutating test through one lock.
    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn missing_database_url_is_reported() {
        // Remember and restore the ambient value: lib unit tests run inside the
        // same process as every other #[cfg(test)] test, and integration tests
        // spawn the server binary as a child process that reads DATABASE_URL.
        let _guard = env_lock();
        let saved = std::env::var("DATABASE_URL").ok();
        std::env::remove_var("DATABASE_URL");
        let result = Config::from_env();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("DATABASE_URL"));
        match saved {
            Some(value) => std::env::set_var("DATABASE_URL", value),
            None => std::env::remove_var("DATABASE_URL"),
        }
    }

    #[test]
    fn short_session_secret_is_reported() {
        let _guard = env_lock();
        let saved_url = std::env::var("DATABASE_URL").ok();
        let saved_secret = std::env::var("SESSION_SECRET").ok();
        std::env::set_var("DATABASE_URL", "postgresql://postgres:postgres@localhost:5432/postgres");
        std::env::set_var("SESSION_SECRET", "short");
        let result = Config::from_env();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("SESSION_SECRET"));
        match saved_url {
            Some(value) => std::env::set_var("DATABASE_URL", value),
            None => std::env::remove_var("DATABASE_URL"),
        }
        match saved_secret {
            Some(value) => std::env::set_var("SESSION_SECRET", value),
            None => std::env::remove_var("SESSION_SECRET"),
        }
    }
}