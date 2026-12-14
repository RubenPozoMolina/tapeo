//! Error handling for Tapeo application

use std::fmt;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Clone)]
pub enum AppError {
    NotFound,
    BadRequest(String),
    Unauthorized,
    Forbidden,
    DatabaseError(String),
    InternalError,
    ValidationError(Vec<String>),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::NotFound => write!(f, "Resource not found"),
            AppError::BadRequest(msg) => write!(f, "Bad request: {}", msg),
            AppError::Unauthorized => write!(f, "Unauthorized"),
            AppError::Forbidden => write!(f, "Forbidden"),
            AppError::DatabaseError(msg) => write!(f, "Database error: {}", msg),
            AppError::InternalError => write!(f, "Internal server error"),
            AppError::ValidationError(errors) => write!(f, "Validation errors: {:?}", errors),
        }
    }
}

impl std::error::Error for AppError {}

pub fn log_error(error: &AppError) {
    tracing::error!("Application error: {}", error);
}
