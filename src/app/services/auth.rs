//! Authentication service
//! 
//! Handles user authentication, session management, and password hashing.

use chrono::Utc;
use uuid::Uuid;
use deadpool_postgres::Pool;
use crate::security::{hash_password, verify_password, generate_session_token, calculate_session_expiry};
use crate::app::error::AppError;
use tracing::{info, warn, error, Instrument};

/// Service for authentication operations
pub struct AuthService {
    pool: Pool,
}

impl AuthService {
    /// Create a new auth service
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    /// Create admin user if one doesn't exist
    pub async fn create_admin_user(&self, username: &str, password: &str) -> Result<Uuid, AppError> {
        let pool = self.pool.clone();
        let username = username.to_string();
        let password = password.to_string();
        
        let client = pool.get().await
            .map_err(|e| AppError::Database(e.to_string()))?;
        
        // Check if admin exists
        let exists = client
            .query_one(
                "SELECT 1 FROM users WHERE username = $1",
                &[&username],
            )
            .await
            .is_ok();

        if exists {
            info!("Admin user already exists, skipping creation");
            
            // Return the existing user's ID
            let row = client
                .query_one("SELECT id FROM users WHERE username = $1", &[&username])
                .await
                .map_err(|e| AppError::Database(e.to_string()))?;
            
            let id: Uuid = row.get("id");
            Ok(id)
        } else {
            info!("Creating admin user");
            
            let password_hash = hash_password(&password);
            let user_id = Uuid::new_v4();
            let now = Utc::now();

            client
                .execute(
                    "
                    INSERT INTO users (id, username, password_hash, active, created_at)
                    VALUES ($1, $2, $3, TRUE, $4)
                    ",
                    &[&user_id, &username, &password_hash, &now],
                )
                .await
                .map_err(|e| {
                    error!("Failed to create admin user: {}", e);
                    AppError::Database(e.to_string())
                })?;

            info!("Admin user created successfully");
            Ok(user_id)
        }
    }

    /// Authenticate a user with username and password
    pub async fn authenticate(&self, username: &str, password: &str) -> Result<String, AppError> {
        info!(user = %username, "Attempting authentication");
        
        let pool = self.pool.clone();
        let username = username.to_string();
        
        let client = pool.get().await
            .map_err(|e| AppError::Database(e.to_string()))?;
        
        let query_span = tracing::info_span!("db_auth_query", user = %username);
        
        // Get user by username
        let row = match client
            .query_one(
                "SELECT id, username, password_hash, active FROM users WHERE username = $1",
                &[&username],
            )
            .instrument(query_span.clone())
            .await
        {
            Ok(row) => row,
            Err(_) => {
                warn!(user = %username, "User not found");
                return Err(AppError::InvalidCredentials);
            }
        };

        let user_id: Uuid = row.get("id");
        let stored_hash: String = row.get("password_hash");
        let active: bool = row.get("active");

        if !active {
            warn!(user = %username, "User account is disabled");
            return Err(AppError::AccountDisabled);
        }

        // Verify password
        if !verify_password(&password, &stored_hash).map_err(|e| {
            error!("Password verification error: {}", e);
            AppError::InternalError(e.to_string())
        })? {
            warn!(user = %username, "Invalid password");
            return Err(AppError::InvalidCredentials);
        }

        // Create session
        let token = generate_session_token();
        let expires_at = calculate_session_expiry();

        client
            .execute(
                "
                INSERT INTO sessions (token, user_id, expires_at, created_at)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (token) DO UPDATE SET
                    user_id = $2,
                    expires_at = $3,
                    created_at = $4
                ",
                &[&token, &user_id, &expires_at, &Utc::now()],
            )
            .instrument(query_span)
            .await
            .map_err(|e| {
                error!("Failed to create session: {}", e);
                AppError::Database(e.to_string())
            })?;

        info!(user = %username, session = %token, "Authentication successful");
        Ok(token)
    }

    /// Validate a session token
    pub async fn validate_session(&self, token: &str) -> Result<(Uuid, String), AppError> {
        let pool = self.pool.clone();
        let token = token.to_string();
        
        let client = pool.get().await
            .map_err(|e| AppError::Database(e.to_string()))?;
        
        let row = client
            .query_one(
                "SELECT s.user_id FROM sessions s JOIN users u ON s.user_id = u.id WHERE s.token = $1 AND s.expires_at > $2",
                &[&token, &Utc::now()],
            )
            .await
            .map_err(|_| AppError::SessionExpired)?;

        let user_id: Uuid = row.get("user_id");

        // Refresh session expiry
        let _ = client
            .execute(
                "UPDATE sessions SET expires_at = $1 WHERE token = $2",
                &[&calculate_session_expiry(), &token],
            )
            .await;

        // Return a default role since users table doesn't have it
        Ok((user_id, "user".to_string()))
    }
}
