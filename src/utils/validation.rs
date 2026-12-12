//! Input validation utilities.
//!
//! Provides validation functions for user input to ensure data integrity
//! and prevent invalid data from entering the system.

use chrono::{DateTime, Utc};
use regex::Regex;
use once_cell::sync::Lazy;

use crate::models::OrderError;

/// Phone number regex (basic validation - allows common formats)
static PHONE_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^[\d\s\-\+\(\)]{7,20}$").unwrap()
});

/// Name regex (allows letters, spaces, and common name characters)
static NAME_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^[a-zA-Z\s\.\'-]{1,100}$").unwrap()
});

/// Notes max length
pub const NOTES_MAX_LENGTH: usize = 1000;

/// Validate a customer name.
///
/// Returns true if the name is valid (1-100 characters, letters and spaces).
pub fn validate_name(name: &str) -> bool {
    let trimmed = name.trim();
    NAME_REGEX.is_match(trimmed) && trimmed.len() >= 1 && trimmed.len() <= 100
}

/// Validate a phone number.
///
/// Returns true if the phone number is valid (7-20 characters, digits and common separators).
pub fn validate_phone(phone: &str) -> bool {
    let trimmed = phone.trim();
    PHONE_REGEX.is_match(trimmed) && trimmed.len() >= 7 && trimmed.len() <= 20
}

/// Validate notes field.
///
/// Returns true if the notes are valid (empty or up to NOTES_MAX_LENGTH characters).
pub fn validate_notes(notes: Option<&str>) -> bool {
    match notes {
        Some(n) => n.len() <= NOTES_MAX_LENGTH,
        None => true,
    }
}

/// Validate a quantity for cart items.
///
/// Returns true if quantity is positive (>= 1).
pub fn validate_quantity(quantity: u32) -> bool {
    quantity > 0
}

/// Validate a quantity string from form input.
///
/// Parses the string and returns Ok(quantity) on success, or an error message on failure.
pub fn parse_quantity(s: &str) -> Result<u32, String> {
    match s.trim().parse::<u32>() {
        Ok(q) if q > 0 => Ok(q),
        Ok(_) => Err("Quantity must be positive".to_string()),
        Err(_) => Err("Invalid quantity format".to_string()),
    }
}

/// Validate a pickup time.
///
/// Returns Ok(()) if the time is in the future and within reasonable bounds.
pub fn validate_pickup_time(pickup_time: &DateTime<Utc>) -> Result<(), OrderError> {
    let now = Utc::now();
    
    // Check if pickup time is in the past
    if *pickup_time < now {
        return Err(OrderError::PickupTimeNotFuture);
    }
    
    // Warn but don't error for times more than 24 hours in future
    let max_pickup = now + chrono::Duration::hours(24);
    if *pickup_time > max_pickup {
        tracing::warn!("Pickup time {} is more than 24 hours in the future", pickup_time);
        // We allow this, just log a warning
    }
    
    Ok(())
}

/// Validate customer input for order creation.
///
/// Performs all necessary validations and returns appropriate errors.
pub fn validate_customer_input(
    name: &str,
    phone: &str,
    pickup_time: &DateTime<Utc>,
    notes: Option<&str>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    
    if !validate_name(name) {
        errors.push("Invalid customer name. Please enter your full name.".to_string());
    }
    
    if !validate_phone(phone) {
        errors.push("Invalid phone number. Please enter a valid phone number (7-20 characters).".to_string());
    }
    
    if let Err(_) = validate_pickup_time(pickup_time) {
        errors.push("Pickup time must be in the future.".to_string());
    }
    
    if !validate_notes(notes) {
        errors.push(format!("Notes too long. Maximum {} characters allowed.", NOTES_MAX_LENGTH));
    }
    
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" "))
    }
}

/// Validate product availability from a database.
///
/// Checks that products exist and are available for ordering.
pub fn validate_products_available(
    products: &[(i32, bool, String)], // (id, available, name)
) -> Result<(), OrderError> {
    for (id, available, name) in products {
        if !available {
            return Err(OrderError::ProductNotAvailable(*id));
        }
        _ = name; // Use the name for potential error messages
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_name() {
        assert!(validate_name("John Doe"));
        assert!(validate_name("Mary O'Brien"));
        assert!(validate_name("Jean-Paul"));
        assert!(!validate_name(""));
        assert!(!validate_name("John<Doe"));
        assert!(!validate_name(""));
    }

    #[test]
    fn test_validate_phone() {
        assert!(validate_phone("555-1234"));
        assert!(validate_phone("+1-555-123-4567"));
        assert!(validate_phone("555 123 4567"));
        assert!(validate_phone("(555) 123-4567"));
        assert!(!validate_phone("123")); // Too short
        assert!(!validate_phone("abc-def-ghij")); // Invalid characters
    }

    #[test]
    fn test_validate_quantity() {
        assert!(validate_quantity(1));
        assert!(validate_quantity(100));
        assert!(!validate_quantity(0));
    }

    #[test]
    fn test_parse_quantity() {
        assert_eq!(parse_quantity("1"), Ok(1));
        assert_eq!(parse_quantity("10"), Ok(10));
        assert_eq!(parse_quantity(" 5 "), Ok(5));
        assert!(parse_quantity("0").is_err());
        assert!(parse_quantity("-1").is_err());
        assert!(parse_quantity("abc").is_err());
    }

    #[test]
    fn test_validate_notes() {
        assert!(validate_notes(None));
        assert!(validate_notes(Some("")));
        assert!(validate_notes(Some("Short note")));
        let long_note = "x".repeat(NOTES_MAX_LENGTH);
        assert!(validate_notes(Some(&long_note)));
        let too_long = "x".repeat(NOTES_MAX_LENGTH + 1);
        assert!(!validate_notes(Some(&too_long)));
    }

    #[test]
    fn test_validate_pickup_time() {
        // Future time should be valid
        let future = Utc::now() + chrono::Duration::hours(2);
        assert!(validate_pickup_time(&future).is_ok());
        
        // Past time should be invalid
        let past = Utc::now() - chrono::Duration::hours(2);
        assert!(validate_pickup_time(&past).is_err());
    }
}
