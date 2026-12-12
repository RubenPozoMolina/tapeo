//! CSRF protection utilities
//! 
//! Implements double-submit cookie pattern for CSRF protection.

use rand::{distributions::Alphanumeric, Rng};

/// Token length in bytes (32 bytes = 256 bits of entropy)
const TOKEN_LENGTH: usize = 32;

/// Generate a random CSRF token
/// 
/// # Returns
/// A URL-safe random token string
pub fn generate_csrf_token() -> String {
    generate_secure_token(TOKEN_LENGTH)
}

/// Generate a secure random token
/// 
/// # Arguments
/// * `length` - Number of random bytes to generate
/// 
/// # Returns
/// A URL-safe base64-encoded token string
pub fn generate_secure_token(length: usize) -> String {
    use base64::{engine::general_purpose::URL_SAFE, Engine as _};
    
    let bytes: Vec<u8> = (0..length)
        .map(|_| rand::random::<u8>())
        .collect();
    
    URL_SAFE.encode(&bytes)
}

/// Validate a CSRF token
/// 
/// # Arguments
/// * `token` - The token to validate
/// 
/// # Returns
/// `true` if the token is valid (non-empty and proper length), `false` otherwise
pub fn validate_csrf_token(token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    
    // URL-safe base64 tokens should not contain certain characters
    // and should be of reasonable length (32 bytes encodes to ~43 characters)
    use base64::Engine;
    match base64::engine::general_purpose::URL_SAFE.decode(token) {
        Ok(bytes) => bytes.len() >= 16, // Accept anything longer than 16 bytes
        Err(_) => false,
    }
}

/// Validate and sanitize user input to prevent XSS
/// 
/// # Arguments
/// * `input` - The string to sanitize
/// 
/// # Returns
/// A sanitized string with HTML special characters escaped
pub fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_csrf_token() {
        let token = generate_csrf_token();
        
        assert!(!token.is_empty());
        use base64::Engine;
        use base64::engine::general_purpose::URL_SAFE;
        assert_eq!(URL_SAFE.decode(&token).unwrap().len(), 32);
    }

    #[test]
    fn test_csrf_token_uniqueness() {
        let token1 = generate_csrf_token();
        let token2 = generate_csrf_token();
        
        assert_ne!(token1, token2);
    }

    #[test]
    fn test_validate_csrf_token() {
        assert!(validate_csrf_token(&generate_csrf_token()));
        assert!(!validate_csrf_token(""));
        assert!(!validate_csrf_token("invalid==="));
    }

    #[test]
    fn test_escape_html() {
        assert_eq!(escape_html("<script>alert('xss')</script>"), "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;");
        assert_eq!(escape_html("Hello & Goodbye"), "Hello &amp; Goodbye");
        assert_eq!(escape_html("\"quoted\""), "&quot;quoted&quot;");
    }
}
