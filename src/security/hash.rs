//! Password hashing utilities
//! 
//! Uses Argon2id for secure password hashing with configurable parameters.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};

/// Hash a plain text password
/// 
/// # Arguments
/// * `password` - The plain text password to hash
/// 
/// # Returns
/// A hash string that can be stored in the database
/// 
/// # Panics
/// Panics if the hashing fails (should not happen with proper input)
pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    
    argon2
        .hash_password(password.as_bytes(), &salt)
        .expect("Failed to hash password")
        .to_string()
}

/// Verify a password against its hash
/// 
/// # Arguments
/// * `password` - The plain text password to verify
/// * `hash_str` - The stored hash string
/// 
/// # Returns
/// `true` if the password matches the hash, `false` otherwise
pub fn verify_password(password: &str, hash_str: &str) -> Result<bool, hash_password_error::Error> {
    let hash =
        PasswordHash::new(hash_str).map_err(|e| hash_password_error::Error::Algorithm(e.to_string()))?;
    
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok())
}

/// Module-level error type for password verification
mod hash_password_error {
    #[derive(Debug)]
    pub enum Error {
        Algorithm(String),
        Verification,
    }
    
    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Error::Algorithm(s) => write!(f, "algorithm error: {}", s),
                Error::Verification => write!(f, "verification failed"),
            }
        }
    }
    
    impl std::error::Error for Error {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_and_verify_password() {
        let password = "secure_password_123";
        let hash = hash_password(password);
        
        assert!(verify_password(password, &hash).unwrap());
        assert!(!verify_password("wrong_password", &hash).unwrap());
        
        // Hash should be different each time (salt)
        let hash2 = hash_password(password);
        assert_ne!(hash, hash2);
    }

    #[test]
    fn test_hash_format() {
        let password = "test_password";
        let hash = hash_password(password);
        
        // Argon2 hash format: $argon2id$v=19$m=...$...
        assert!(hash.starts_with("$argon2"));
    }
}
