//! Input validation utilities

/// Validate phone number format
/// Accepts formats like:
/// - +1234567890
/// - 123-456-7890
/// - 1234567890
pub fn is_valid_phone(phone: &str) -> bool {
    let cleaned: String = phone.chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    
    cleaned.len() >= 7 && cleaned.len() <= 20
}

/// Validate that quantity is positive
pub fn is_positive_quantity(quantity: i32) -> bool {
    quantity > 0
}

/// Validate that a datetime is in the future
pub fn is_future_time(time: &chrono::DateTime<chrono::Utc>) -> bool {
    *time > chrono::Utc::now()
}

/// Validate email format (basic check)
pub fn is_valid_email(email: &str) -> bool {
    email.contains('@') && email.contains('.') && email.len() > 5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phone_validation() {
        assert!(is_valid_phone("+1234567890"));
        assert!(is_valid_phone("1234567890"));
        assert!(!is_valid_phone(""));
        assert!(!is_valid_phone("abc"));
    }

    #[test]
    fn test_quantity_validation() {
        assert!(is_positive_quantity(1));
        assert!(!is_positive_quantity(0));
        assert!(!is_positive_quantity(-1));
    }

    #[test]
    fn test_future_time() {
        let future = chrono::Utc::now() + chrono::Duration::hours(1);
        let past = chrono::Utc::now() - chrono::Duration::hours(1);
        
        assert!(is_future_time(&future));
        assert!(!is_future_time(&past));
    }

    #[test]
    fn test_email_validation() {
        assert!(is_valid_email("test@example.com"));
        assert!(!is_valid_email("invalid"));
        assert!(!is_valid_email("@"));
    }
}
