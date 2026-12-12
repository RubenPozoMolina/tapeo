//! Cookie and session utilities
//! 
//! Provides secure session token generation and cookie handling.

use rand::{distributions::Alphanumeric, Rng};
use chrono::{Utc, Duration};

/// Session cookie name
pub const SESSION_COOKIE_NAME: &str = "session";

/// CSRF cookie name
pub const CSRF_COOKIE_NAME: &str = "__csrf";

/// Default session duration (24 hours)
const SESSION_DURATION_HOURS: i64 = 24;

/// Generate a session token
/// 
/// Uses a cryptographically secure random generator.
/// 
/// # Returns
/// A random session token string (URL-safe base64 encoded)
pub fn generate_session_token() -> String {
    use base64::{engine::general_purpose::URL_SAFE, Engine as _};
    
    let bytes: Vec<u8> = (0..32)
        .map(|_| rand::random::<u8>())
        .collect();
    
    URL_SAFE.encode(&bytes)
}

/// Generate a secure random token of specified length
/// 
/// # Arguments
/// * `length` - Number of bytes to generate
/// 
/// # Returns
/// A random token string
pub fn generate_secure_token(length: usize) -> String {
    use base64::{engine::general_purpose::URL_SAFE, Engine as _};
    
    let bytes: Vec<u8> = (0..length)
        .map(|_| rand::random::<u8>())
        .collect();
    
    URL_SAFE.encode(&bytes)
}

/// Calculate session expiration time
/// 
/// # Returns
/// A UTC timestamp representing when the session expires
pub fn calculate_session_expiry() -> chrono::DateTime<Utc> {
    Utc::now() + Duration::hours(SESSION_DURATION_HOURS)
}

/// Cookie configuration for secure cookies
#[derive(Debug, Clone)]
pub struct CookieConfig {
    pub name: &'static str,
    pub path: String,
    pub max_age: Option<usize>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: SameSite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    Strict,
    Lax,
    None,
}

impl std::fmt::Display for SameSite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SameSite::Strict => write!(f, "Strict"),
            SameSite::Lax => write!(f, "Lax"),
            SameSite::None => write!(f, "None"),
        }
    }
}

impl CookieConfig {
    /// Create session cookie configuration
    pub fn session_cookie(secure: bool) -> Self {
        Self {
            name: SESSION_COOKIE_NAME,
            path: "/private".to_string(),
            max_age: Some((SESSION_DURATION_HOURS * 3600) as usize),
            secure,
            http_only: true,
            same_site: SameSite::Strict,
        }
    }

    /// Create CSRF cookie configuration
    pub fn csrf_cookie(secure: bool) -> Self {
        Self {
            name: CSRF_COOKIE_NAME,
            path: "/private".to_string(),
            max_age: Some((SESSION_DURATION_HOURS * 3600) as usize),
            secure,
            http_only: false, // JavaScript needs to read this
            same_site: SameSite::Strict,
        }
    }

    /// Build cookie header string from configuration
    pub fn to_header_string(&self, value: &str, is_expired: bool) -> String {
        let expires = if is_expired {
            "Thu, 01 Jan 1970 00:00:00 GMT".to_string()
        } else {
            let expiry = calculate_session_expiry();
            expiry.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
        };
        
        let max_age_str = if is_expired {
            String::new()
        } else {
            format!(" Max-Age={}", self.max_age.unwrap_or(86400))
        };
        
        let same_site_str = format!(" SameSite={}", self.same_site);
        let secure_str = if self.secure && !is_expired { " Secure" } else { "" };
        let http_only_str = if self.http_only { " HttpOnly" } else { "" };
        
        format!(
            "{}={}, Path={}, Expires={}; SameSite={}; HttpOnly",
            self.name,
            value,
            self.path,
            expires,
            self.same_site
        )
    }

    /// Build Set-Cookie header for a session cookie
    pub fn session_header(value: &str, is_expired: bool, secure: bool) -> String {
        Self::session_cookie(secure).to_header_string(value, is_expired)
    }

    /// Build Set-Cookie header for a CSRF cookie
    pub fn csrf_header(value: &str, is_expired: bool, secure: bool) -> String {
        Self::csrf_cookie(secure).to_header_string(value, is_expired)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_session_token() {
        let token = generate_session_token();
        
        assert!(!token.is_empty());
        // Should be URL-safe base64 of 32 bytes
        use base64::Engine;
        use base64::engine::general_purpose::URL_SAFE;
        assert_eq!(URL_SAFE.decode(&token).unwrap().len(), 32);
    }

    #[test]
    fn test_session_token_uniqueness() {
        let token1 = generate_session_token();
        let token2 = generate_session_token();
        
        assert_ne!(token1, token2);
    }

    #[test]
    fn test_calculate_session_expiry() {
        let now = Utc::now();
        let expiry = calculate_session_expiry();
        
        let diff = (expiry - now).num_hours();
        assert!((diff - 24).abs() <= 1); // Within 1 hour tolerance
    }

    #[test]
    fn test_cookie_config_session_header() {
        let config = CookieConfig::session_cookie(false);
        let value = "test_token";
        let header = config.to_header_string(value, false);
        
        assert!(header.starts_with("session=test_token"));
        assert!(header.contains("Path=/private"));
        assert!(header.contains("HttpOnly"));
        assert!(header.contains("SameSite=Strict"));
    }
}
