//! Authentication middleware.
//!
//! Handles session validation, login/logout, and user authentication.

use base64::Engine;
use tiny_http::Request;

use crate::context::AppState;
use crate::models::User;
use crate::utils::{parse_signed_cookie, verify_session};

/// Database connection pool type alias
type DbPool = r2d2::Pool<r2d2_postgres::PostgresConnectionManager<tokio_postgres::NoTls>>;

/// Authentication result
pub enum AuthResult {
    /// User is authenticated
    Authenticated(User),
    /// User is not authenticated
    Unauthenticated,
    /// Session is invalid/expired
    InvalidSession,
    /// Server error
    InternalError(String),
}

/// Extract the user from a request's session cookie.
///
/// Returns the authenticated user if one exists and is valid.
pub fn get_authenticated_user(
    request: &Request,
    app_state: &AppState,
) -> AuthResult {
    // Get session cookie from Cookie header
    let cookie_value = request
        .headers()
        .iter()
        .find(|h| h.field.as_str() == "cookie" || h.field.as_str() == "Cookie")
        .and_then(|h| {
            h.value.as_str()
                .split(';')
                .find_map(|part| {
                    let part = part.trim();
                    part.strip_prefix("session=")
                        .map(|s| s.trim())
                })
        });

    let cookie_value = match cookie_value {
        Some(v) => v,
        None => return AuthResult::Unauthenticated,
    };

    // Decode base64 cookie value
    let decoded = match base64::engine::general_purpose::STANDARD.decode(cookie_value) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return AuthResult::InvalidSession,
        },
        Err(_) => return AuthResult::InvalidSession,
    };

    // Parse token and signature
    let (token, signature) = match parse_signed_cookie(&decoded) {
        Some(p) => p,
        None => return AuthResult::InvalidSession,
    };

    // Verify signature
    if !verify_session(token, signature, &app_state.session_secret) {
        return AuthResult::InvalidSession;
    }

    // Look up user from session token in database
    match get_user_by_session(token, &app_state.db_pool) {
        Ok(Some(user)) => AuthResult::Authenticated(user),
        Ok(None) => AuthResult::InvalidSession,
        Err(e) => {
            tracing::error!("Database error during auth: {}", e);
            AuthResult::InternalError(e.to_string())
        }
    }
}

/// Get user by session token from database.
fn get_user_by_session(
    token: &str,
    db_pool: &DbPool,
) -> Result<Option<User>, String> {
    let mut conn = match db_pool.get() {
        Ok(c) => c,
        Err(e) => return Err(format!("Pool error: {}", e)),
    };

    // First, get session from sessions table
    let user_id_expires: Option<(i32, chrono::DateTime<chrono::Utc>)> =
        match conn.query_opt(
            "SELECT user_id, expires_at FROM sessions WHERE id = $1",
            &[&token],
        ) {
            Ok(rows) => rows.map(|row| (row.get(0), row.get(1))),
            Err(e) => return Err(format!("Query error: {}", e)),
        };

    if let Some((user_id, expires_at)) = user_id_expires {
        // Check if expired
        if chrono::Utc::now() > expires_at {
            // Delete expired session
            let _ = conn.execute("DELETE FROM sessions WHERE id = $1", &[&token]);
            return Ok(None);
        }

        // Get user
        let user: Option<User> = match conn.query_opt(
            "SELECT id, username, password_hash, created_at, last_login FROM users WHERE id = $1",
            &[&user_id],
        ) {
            Ok(rows) => rows.map(|row| User::from_row(&row)),
            Err(e) => return Err(format!("Query error: {}", e)),
        };

        // Update last login
        if user.is_some() {
            let _ = conn.execute(
                "UPDATE users SET last_login = NOW() WHERE id = $1",
                &[&user_id],
            );
        }

        return Ok(user);
    }

    Ok(None)
}

/// Create a session and store it in the database.
///
/// Returns the session token.
pub fn create_session(user_id: i32, db_pool: &DbPool) -> Result<String, String> {
    use crate::utils::generate_session_token;

    let token = generate_session_token();
    let expires_at = chrono::Utc::now() + chrono::Duration::hours(24);

    let mut conn = match db_pool.get() {
        Ok(c) => c,
        Err(e) => return Err(format!("Pool error: {}", e)),
    };

    // Delete existing sessions for this user
    let _ = conn.execute("DELETE FROM sessions WHERE user_id = $1", &[&user_id]);

    // Insert new session
    match conn.execute(
        "INSERT INTO sessions (id, user_id, expires_at) VALUES ($1, $2, $3)",
        &[&token, &(user_id as i64), &expires_at],
    ) {
        Ok(_) => Ok(token),
        Err(e) => Err(format!("Insert error: {}", e)),
    }
}

/// Invalidate a session.
pub fn invalidate_session(token: &str, db_pool: &DbPool) -> Result<(), String> {
    let mut conn = match db_pool.get() {
        Ok(c) => c,
        Err(e) => return Err(format!("Pool error: {}", e)),
    };
    let _ = conn.execute("DELETE FROM sessions WHERE id = $1", &[&token]);
    Ok(())
}

/// Create authentication cookie header.
pub fn create_auth_cookie(token: &str, signature: &str, secure: bool) -> String {
    let signed = format!("{}:{}", token, signature);
    let encoded = base64::engine::general_purpose::STANDARD.encode(signed.as_bytes());

    format!(
        "session={}; Path=/; Max-Age=86400; HttpOnly; SameSite=Strict{}",
        encoded,
        if secure { "; Secure" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sign_and_verify_session() {
        let secret: [u8; 32] = [42u8; 32];
        let token = "test-token";
        let signature = crate::utils::sign_session(token, &secret);

        assert!(verify_session(token, &signature, &secret));
        assert!(!verify_session("different-token", &signature, &secret));
    }
}
