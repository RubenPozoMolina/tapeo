//! Input validation utilities.

use crate::errors::{AppError, AppResult};

/// Validate a name field.
pub fn validate_name(name: &str) -> AppResult<()> {
    let trimmed = name.trim();
    if trimmed.len() < 2 {
        return Err(AppError::BadRequest("Name must be at least 2 characters".to_string()));
    }
    if trimmed.len() > 200 {
        return Err(AppError::BadRequest("Name must be at most 200 characters".to_string()));
    }
    if trimmed.contains('<') || trimmed.contains('>') {
        return Err(AppError::BadRequest("Name cannot contain HTML tags".to_string()));
    }
    Ok(())
}

/// Validate a phone number.
pub fn validate_phone(phone: &str) -> AppResult<()> {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 {
        return Err(AppError::BadRequest("Phone number must have at least 7 digits".to_string()));
    }
    Ok(())
}

/// Validate a quantity.
pub fn validate_quantity(quantity: i32) -> AppResult<()> {
    if quantity < 1 {
        return Err(AppError::BadRequest("Quantity must be at least 1".to_string()));
    }
    if quantity > 100 {
        return Err(AppError::BadRequest("Quantity must be at most 100".to_string()));
    }
    Ok(())
}
