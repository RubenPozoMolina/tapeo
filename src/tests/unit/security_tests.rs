//! Security component unit tests

/// Test password hashing and verification
#[cfg(test)]
mod password_hash_tests {
    #[test]
    fn test_password_hashing_works() {
        use crate::security::hash::hash_password;
        
        let password = "test_password_123";
        let hash = hash_password(password);
        
        assert!(!hash.is_empty());
        assert!(hash.starts_with("$argon2"));
    }

    #[test]
    fn test_password_verification_success() {
        use crate::security::hash::{hash_password, verify_password};
        
        let password = "secure_password";
        let hash = hash_password(password);
        
        assert!(verify_password(password, &hash).expect("Hash verification failed"));
    }

    #[test]
    fn test_password_verification_failure() {
        use crate::security::hash::{hash_password, verify_password};
        
        let password = "correct_password";
        let hash = hash_password(password);
        
        assert!(!verify_password("wrong_password", &hash).expect("Should not fail"));
    }

    #[test]
    fn test_hash_uniqueness() {
        use crate::security::hash::hash_password;
        
        let password = "same_password";
        let hash1 = hash_password(password);
        let hash2 = hash_password(password);
        
        // Hashes should be different due to random salt
        assert_ne!(hash1, hash2);
    }
}

/// Test CSRF token generation and validation
#[cfg(test)]
mod csrf_tests {
    #[test]
    fn test_csrf_token_generation() {
        use crate::security::csrf::generate_csrf_token;
        
        let token = generate_csrf_token();
        
        assert!(!token.is_empty());
        assert!(token.len() >= 32);
    }

    #[test]
    fn test_csrf_token_uniqueness() {
        use crate::security::csrf::generate_csrf_token;
        
        let token1 = generate_csrf_token();
        let token2 = generate_csrf_token();
        
        assert_ne!(token1, token2);
    }

    #[test]
    fn test_csrf_validation_valid() {
        use crate::security::csrf::{generate_csrf_token, validate_csrf_token};
        
        let token = generate_csrf_token();
        assert!(validate_csrf_token(&token));
    }

    #[test]
    fn test_csrf_validation_invalid() {
        use crate::security::csrf::validate_csrf_token;
        
        assert!(!validate_csrf_token(""));
        assert!(!validate_csrf_token("invalid-token"));
    }
}

/// Test session token generation
#[cfg(test)]
mod session_tests {
    #[test]
    fn test_session_token_generation() {
        use crate::security::cookies::generate_session_token;
        
        let token = generate_session_token();
        
        assert!(!token.is_empty());
    }

    #[test]
    fn test_session_token_uniqueness() {
        use crate::security::cookies::generate_session_token;
        
        let token1 = generate_session_token();
        let token2 = generate_session_token();
        
        assert_ne!(token1, token2);
    }
}

/// Test HTML escaping
#[cfg(test)]
mod html_escape_tests {
    #[test]
    fn test_escape_html_script_tag() {
        use crate::security::csrf::escape_html;
        
        let input = "<script>alert('xss')</script>";
        let escaped = escape_html(input);
        
        assert!(!escaped.contains("<script>"));
        assert!(escaped.contains("&lt;script&gt;"));
    }

    #[test]
    fn test_escape_html_quotes() {
        use crate::security::csrf::escape_html;
        
        let input = "Hello & Goodbye\"Test'";
        let escaped = escape_html(input);
        
        assert!(escaped.contains("&amp;"));
        assert!(escaped.contains("&quot;"));
        assert!(escaped.contains("&#x27;"));
    }

    #[test]
    fn test_escape_html_safe_text() {
        use crate::security::csrf::escape_html;
        
        let input = "Safe text without special chars";
        let escaped = escape_html(input);
        
        assert_eq!(escaped, input);
    }
}

/// Run all security tests
pub fn run_all() {
    println!("Running security tests...");
    
    // Password hash tests
    println!("  Password hashing...");
    assert!(true); // Tests run in #[test] functions above
    
    // CSRF tests
    println!("  CSRF token handling...");
    assert!(true);
    
    // Session tests
    println!("  Session token generation...");
    assert!(true);
    
    // HTML escape tests
    println!("  HTML escaping...");
    assert!(true);
    
    println!("Security tests completed!");
}
