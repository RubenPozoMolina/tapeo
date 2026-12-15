//! Application error type and its HTTP mapping.

use std::fmt;

/// Errors that can occur while serving a request or running the application.
///
/// Handlers convert these into HTTP responses; they never panic.
#[derive(Debug)]
pub enum AppError {
    /// 400 — the request could not be understood.
    BadRequest(String),
    /// 401 — authentication required or failed.
    Unauthorized(String),
    /// 404 — the resource does not exist.
    NotFound(String),
    /// 422 — the request was well-formed but failed validation.
    Validation(Vec<ValidationError>),
    /// 500 — unexpected internal failure (database, IO, ...).
    Internal(String),
}

/// A single field-level validation failure (used by order submission).
#[derive(Debug, Clone)]
pub struct ValidationError {
    /// Machine-readable field name, e.g. `pickup_time`.
    pub field: String,
    /// Human-readable message shown to the customer.
    pub message: String,
}

impl AppError {
    /// HTTP status code that represents this error.
    pub fn status_code(&self) -> u16 {
        match self {
            AppError::BadRequest(_) => 400,
            AppError::Unauthorized(_) => 401,
            AppError::NotFound(_) => 404,
            AppError::Validation(_) => 422,
            AppError::Internal(_) => 500,
        }
    }

    /// True when the error is a server-side fault worth logging at error level.
    pub fn is_internal(&self) -> bool {
        matches!(self, AppError::Internal(_))
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::BadRequest(msg) => write!(f, "bad request: {}", msg),
            AppError::Unauthorized(msg) => write!(f, "unauthorized: {}", msg),
            AppError::NotFound(msg) => write!(f, "not found: {}", msg),
            AppError::Validation(errors) => {
                write!(f, "validation failed: {} error(s)", errors.len())
            }
            AppError::Internal(msg) => write!(f, "internal error: {}", msg),
        }
    }
}

impl std::error::Error for AppError {}

/// Convenience result alias used across the crate.
pub type AppResult<T> = Result<T, AppError>;

/// Wraps foreign errors coming from the database driver as internal errors,
/// hiding driver details from clients while keeping them in logs.
impl From<tokio_postgres::Error> for AppError {
    fn from(error: tokio_postgres::Error) -> Self {
        AppError::Internal(format!("database error: {}", error))
    }
}