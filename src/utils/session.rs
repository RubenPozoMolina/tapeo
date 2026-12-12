//! Session management utilities.
//!
//! Handles secure cookie generation, validation, and session token creation.

use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

/// Default session duration (24 hours)
pub const SESSION_DURATION_HOURS: i64 = 24;

/// Generate a cryptographically secure session token.
/// 
/// This creates a 32-byte random token suitable for session identification.
pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Create a session ID from a user ID and secret key.
///
/// This creates a deterministic session ID that can be validated using HMAC.
#[deprecated(note = "Using random tokens with database storage instead")]
pub fn create_session_id(user_id: i32, secret_key: &[u8; 32]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(secret_key);
    hasher.update(user_id.to_le_bytes());
    
    let hash = hasher.finalize();
    base64::engine::general_purpose::STANDARD.encode(hash)
}

/// Create an HMAC signature for a session token.
///
/// This is used to sign session cookies so they cannot be forged.
pub fn sign_session(token: &str, secret: &[u8; 32]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(secret);
    hasher.update(token.as_bytes());
    
    let hash = hasher.finalize();
    base64::engine::general_purpose::STANDARD.encode(hash)
}

/// Verify a signed session token.
///
/// Returns true if the token has a valid signature.
pub fn verify_session(token: &str, signature: &str, secret: &[u8; 32]) -> bool {
    let expected_signature = sign_session(token, secret);
    signature == expected_signature
}

/// Parse a signed cookie (format: "token:signature").
///
/// Returns (token, signature) if valid format, None otherwise.
pub fn parse_signed_cookie(cookie: &str) -> Option<(&str, &str)> {
    let parts: Vec<&str> = cookie.splitn(2, ':').collect();
    if parts.len() == 2 {
        Some((parts[0], parts[1]))
    } else {
        None
    }
}

/// Create a session cookie header value.
///
/// The cookie is signed, HttpOnly, Secure (for HTTPS), and SameSite=Strict.
pub fn create_session_cookie(
    token: &str,
    signature: &str,
    max_age_seconds: i64,
    secure: bool,
) -> String {
    let signed_token = format!("{}:{}", token, signature);
    let encoded = base64::engine::general_purpose::STANDARD.encode(signed_token.as_bytes());
    let mut cookie = format!(
        "session={}; Path=/; Max-Age={}; HttpOnly; SameSite=Strict",
        encoded,
        max_age_seconds
    );
    
    if secure {
        cookie.push_str("; Secure");
    }
    
    cookie
}

/// Extract user info from a valid session.
///
/// Returns Some(user) if the session is valid, None otherwise.
#[allow(dead_code)]
pub fn get_user_from_session(
    signed_cookie: Option<&str>,
    secret: &[u8; 32],
) -> Option<String> {
    let cookie = signed_cookie?;
    
    // Decode the cookie value
    let decoded = base64::engine::general_purpose::STANDARD.decode(cookie).ok()?;
    let cookie_str = String::from_utf8(decoded).ok()?;
    
    // Parse token and signature
    let (token, signature) = parse_signed_cookie(&cookie_str)?;
    
    // Verify signature
    if verify_session(token, signature, secret) {
        Some(token.to_string())
    } else {
        None
    }
}
