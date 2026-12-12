//! User model for authentication.
//!
//! Handles user accounts, password hashing with argon2, and session management.

use std::fmt;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use thiserror::Error;

/// Errors related to user operations
#[derive(Debug, Error)]
pub enum UserError {
    #[error("Invalid username or password")]
    InvalidCredentials,

    #[error("User not found")]
    NotFound,

    #[error("Password hash error: {0}")]
    HashError(String),
}

/// Application user (staff/admin)
#[derive(Debug, Clone)]
pub struct User {
    pub id: i32,
    pub username: String,
    pub password_hash: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_login: Option<chrono::DateTime<chrono::Utc>>,
}

impl User {
    /// Create a new user with a hashed password
    pub fn new(username: String, password: &str) -> Result<Self, UserError> {
        let password_hash = Self::hash_password(password)?;
        
        Ok(Self {
            id: 0, // Will be set by database
            username,
            password_hash,
            created_at: chrono::Utc::now(),
            last_login: None,
        })
    }

    /// Hash a password using argon2
    pub fn hash_password(password: &str) -> Result<String, UserError> {
        let salt = SaltString::generate(&mut OsRng);
        let argon2 = Argon2::default();
        let hash = argon2
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| UserError::HashError(e.to_string()))?
            .to_string();
        Ok(hash)
    }

    /// Verify a password against the stored hash
    pub fn verify_password(&self, password: &str) -> Result<(), UserError> {
        let hash = PasswordHash::new(&self.password_hash)
            .map_err(|e| UserError::HashError(e.to_string()))?;
        
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .map_err(|_| UserError::InvalidCredentials)?;
        Ok(())
    }

    /// Create a user from a database row
    pub fn from_row(row: &postgres::Row) -> Self {
        Self {
            id: row.get("id"),
            username: row.get("username"),
            password_hash: row.get("password_hash"),
            created_at: row.try_get("created_at").unwrap_or_else(|_| chrono::Utc::now()),
            last_login: row.get("last_login"),
        }
    }
}

impl fmt::Display for User {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "User(id={}, username={})", self.id, self.username)
    }
}

/// Session data stored in the database
#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub user_id: i32,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl Session {
    /// Create a new session with a given ID and expiration
    pub fn new(id: String, user_id: i32, expires_at: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            id,
            user_id,
            expires_at,
            created_at: chrono::Utc::now(),
        }
    }

    /// Check if the session has expired
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now() > self.expires_at
    }

    /// Create a session from a database row
    pub fn from_row(row: &postgres::Row) -> Self {
        Self {
            id: row.get("id"),
            user_id: row.get("user_id"),
            expires_at: row.get("expires_at"),
            created_at: row.get("created_at"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_password_hashing_and_verification() {
        let password = "secure_password_123";
        
        let user = User::new("testuser".to_string(), password).unwrap();
        
        // Verify correct password
        assert!(user.verify_password(password).is_ok());
        
        // Verify incorrect password fails
        assert!(user.verify_password("wrong_password").is_err());
    }

    #[test]
    fn test_session_expiry() {
        let session_id = "test-session-id".to_string();
        let user_id = 1;
        
        // Session that expires in 1 hour (not expired)
        let future_time = chrono::Utc::now() + chrono::Duration::hours(1);
        let active_session = Session::new(session_id.clone(), user_id, future_time);
        assert!(!active_session.is_expired());
        
        // Session that expired 1 hour ago
        let past_time = chrono::Utc::now() - chrono::Duration::hours(1);
        let expired_session = Session::new(session_id, user_id, past_time);
        assert!(expired_session.is_expired());
    }
}
