//! Unit tests for auth module

#[cfg(test)]
mod tests {
    use crate::auth;

    #[test]
    fn test_hash_password_returns_hash() {
        let password = "testpassword123";
        let hash = auth::hash_password(password).unwrap();
        
        assert!(!hash.is_empty());
        assert_ne!(hash, password);
        assert!(hash.starts_with("$argon2"));
    }

    #[test]
    fn test_verify_password_correct() {
        let password = "testpassword123";
        let hash = auth::hash_password(password).unwrap();
        
        let result = auth::verify_password(password, &hash).unwrap();
        assert!(result);
    }

    #[test]
    fn test_verify_password_incorrect() {
        let password = "testpassword123";
        let hash = auth::hash_password(password).unwrap();
        
        let result = auth::verify_password("wrongpassword", &hash).unwrap();
        assert!(!result);
    }

    #[test]
    fn test_hash_is_deterministic_for_verification() {
        let password = "testpassword123";
        let hash = auth::hash_password(password).unwrap();
        
        // Same password should verify against same hash
        assert!(auth::verify_password(password, &hash).unwrap());
    }

    #[test]
    fn test_different_passwords_different_hashes() {
        let hash1 = auth::hash_password("password1").unwrap();
        let hash2 = auth::hash_password("password2").unwrap();
        
        assert_ne!(hash1, hash2);
    }
}
