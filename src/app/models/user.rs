//! User model
//! 
//! Represents application users (staff/admin).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Application user
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub password_hash: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub active: bool,
}

impl User {
    /// Create a new user
    pub fn new(id: Uuid, username: String, password_hash: String) -> Self {
        Self {
            id,
            username,
            password_hash,
            created_at: chrono::Utc::now(),
            active: true,
        }
    }

    /// Check if user is active
    pub fn is_active(&self) -> bool {
        self.active
    }
}
