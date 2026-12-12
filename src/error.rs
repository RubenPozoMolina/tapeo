//! Application error types.
//!
//! Provides a unified error type that can convert from postgres::Error and other common errors.
//! Note: r2d2::Error cannot implement From directly because r2d2::Error has no public constructors.

use thiserror::Error;

/// Main application error type
#[derive(Error, Debug)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] postgres::Error),

    #[error("Connection pool error: {0}")]
    Pool(#[from] r2d2::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Not found: {0}")]
    NotFound(String),
}

/// Convert postgres::Error to r2d2::Error by creating a pool error.
/// This is a workaround since postgres::Error doesn't implement Into<r2d2::Error>.
pub fn postgres_to_pool_error(err: postgres::Error) -> r2d2::Error {
    // We can't construct r2d2::Error directly, so we create a pool and get an error
    // from attempting to use it. Instead, we return the postgres error wrapped as a string
    // and handle it in the calling code.
    // 
    // For now, we'll return the error message as a generic pool error.
    // The actual error handling pattern should return Result<T, postgres::Error>
    // and let the caller convert to r2d2::Error if needed.
    r2d2::Error::BadConnection(err.to_string())
}
