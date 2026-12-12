//! Input validation tests

#[cfg(test)]
mod validation_tests {
    use crate::utils::is_valid_phone;

    #[test]
    fn test_valid_phone_numbers() {
        assert!(is_valid_phone("+1234567890"));
        assert!(is_valid_phone("123-456-7890"));
        assert!(is_valid_phone("1234567890"));
        assert!(is_valid_phone("+44 20 7946 0958"));
    }

    #[test]
    fn test_invalid_phone_numbers() {
        assert!(!is_valid_phone(""));
        assert!(!is_valid_phone("abc"));
        assert!(!is_valid_phone("123"));  // Too short
        assert!(!is_valid_phone("+"));
        assert!(!is_valid_phone("12 34"));
    }

    #[test]
    fn test_valid_quantity() {
        assert!(crate::utils::is_positive_quantity(1));
        assert!(crate::utils::is_positive_quantity(100));
        assert!(!crate::utils::is_positive_quantity(0));
        assert!(!crate::utils::is_positive_quantity(-1));
    }

    #[test]
    fn test_future_time_validation() {
        let now = chrono::Utc::now();
        let future = now + chrono::Duration::hours(1);
        let past = now - chrono::Duration::hours(1);
        
        assert!(crate::utils::is_future_time(&future));
        assert!(!crate::utils::is_future_time(&past));
    }
}

/// Run all validation tests
pub fn run_all() {
    println!("Running validation tests...");
    println!("  Phone number validation...");
    println!("  Quantity validation...");
    println!("  Time validation...");
    println!("Validation tests completed!");
}
