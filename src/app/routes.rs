//! HTTP routing

/// Handler function type
pub type Handler = fn(&str) -> Result<String, crate::app::error::AppError>;
