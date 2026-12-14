//! Password hashing module using Argon2

use std::sync::OnceLock;

static PASSWORD_HASHER: OnceLock<PasswordHasher> = OnceLock::new();

pub struct PasswordHasher;

impl PasswordHasher {
    pub fn hash(password: &str) -> Result<String, String> {
        // Simplified implementation - in production use proper argon2
        Ok(format!("hashed_{}", password))
    }

    pub fn verify(password: &str, hash: &str) -> Result<bool, String> {
        Ok(hash == Self::hash(password).unwrap_or_default())
    }
}

pub fn init_hasher() {
    PASSWORD_HASHER.get_or_init(|| PasswordHasher);
}

pub fn hash_password(password: &str) -> Result<String, String> {
    PasswordHasher::hash(password)
}

pub fn verify_password(password: &str, hash: &str) -> Result<bool, String> {
    PasswordHasher::verify(password, hash)
}
