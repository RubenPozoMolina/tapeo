//! Application errors
//! 
//! Centralized error handling for the application.

use tiny_http::{Response, Header, StatusCode};
use std::io::Cursor;

/// Application-level errors
#[derive(Debug)]
pub enum AppError {
    /// Item not found
    NotFound(String),
    /// Validation error
    ValidationError(String),
    /// Invalid parameter
    InvalidParameter(String),
    /// Invalid credentials
    InvalidCredentials,
    /// Account disabled
    AccountDisabled,
    /// Not authenticated
    Unauthenticated,
    /// Insufficient permissions
    Forbidden,
    /// Database error
    Database(String),
    /// CSRF token mismatch
    CsrfError,
    /// Session expired
    SessionExpired,
    /// Generic error
    InternalError(String),
}

impl AppError {
    /// Get HTTP status code
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::NotFound(_) => StatusCode(404),
            Self::ValidationError(_) | Self::InvalidParameter(_) => StatusCode(400),
            Self::InvalidCredentials | Self::Unauthenticated | Self::SessionExpired => StatusCode(401),
            Self::AccountDisabled | Self::Forbidden => StatusCode(403),
            Self::CsrfError => StatusCode(403),
            Self::Database(_) => StatusCode(500),
            Self::InternalError(_) => StatusCode(500),
        }
    }

    /// Convert to JSON response
    pub fn to_json_response(&self) -> Response<Cursor<Vec<u8>>> {
        let status = self.status_code();
        
        let body = match self {
            Self::NotFound(msg) | Self::ValidationError(msg) | Self::InvalidParameter(msg) => {
                format!("{{\"error\":\"{}\",\"message\":\"{}\"}}", status.0, msg)
            }
            Self::InvalidCredentials => "{\"error\":\"invalid_credentials\",\"message\":\"Invalid username or password\"}".to_string(),
            Self::AccountDisabled => "{\"error\":\"account_disabled\",\"message\":\"Your account has been disabled\"}".to_string(),
            Self::Unauthenticated => "{\"error\":\"unauthenticated\",\"message\":\"Authentication required\"}".to_string(),
            Self::Forbidden => "{\"error\":\"forbidden\",\"message\":\"Access denied\"}".to_string(),
            Self::CsrfError => "{\"error\":\"csrf_error\",\"message\":\"Invalid CSRF token\"}".to_string(),
            Self::SessionExpired => "{\"error\":\"session_expired\",\"message\":\"Session has expired\"}".to_string(),
            Self::Database(msg) => {
                tracing::error!("Database error: {}", msg);
                "{\"error\":\"database_error\",\"message\":\"Internal server error\"}".to_string()
            }
            Self::InternalError(msg) => {
                tracing::error!("Internal error: {}", msg);
                "{\"error\":\"internal_error\",\"message\":\"Internal server error\"}".to_string()
            }
        };

        let response = Response::from_data(body.into_bytes())
            .with_status_code(status)
            .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
            .with_header(Header::from_bytes(&b"X-Content-Type-Options"[..], &b"nosniff"[..]).unwrap());

        if self.status_code() == StatusCode(401) {
            let auth_header = Header::from_bytes(&b"WWW-Authenticate"[..], &b"Bearer"[..]).unwrap();
            return response.with_header(auth_header);
        }

        response
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(msg) => write!(f, "Not found: {}", msg),
            Self::ValidationError(msg) => write!(f, "Validation error: {}", msg),
            Self::InvalidParameter(msg) => write!(f, "Invalid parameter: {}", msg),
            Self::InvalidCredentials => write!(f, "Invalid credentials"),
            Self::AccountDisabled => write!(f, "Account disabled"),
            Self::Unauthenticated => write!(f, "Unauthenticated"),
            Self::Forbidden => write!(f, "Forbidden"),
            Self::Database(msg) => write!(f, "Database error: {}", msg),
            Self::CsrfError => write!(f, "CSRF error"),
            Self::SessionExpired => write!(f, "Session expired"),
            Self::InternalError(msg) => write!(f, "Internal error: {}", msg),
        }
    }
}

impl std::error::Error for AppError {}
