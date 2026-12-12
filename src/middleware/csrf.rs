//! CSRF protection middleware.
//!
//! Provides CSRF token generation and validation for POST requests.

use crate::utils::generate_session_token;

/// CSRF token header name
pub const CSRF_HEADER_NAME: &str = "X-CSRF-Token";

/// CSRF form field name
pub const CSRF_FIELD_NAME: &str = "_csrf_token";

/// Generate a CSRF token for a session.
///
/// This generates a unique token that must be submitted with state-changing requests.
pub fn generate_csrf_token() -> String {
    generate_session_token()
}

/// Validate a CSRF token.
///
/// Returns true if the token is valid for the given session.
pub fn validate_csrf_token(
    submitted_token: Option<&str>,
    expected_token: &str,
) -> bool {
    match submitted_token {
        Some(token) => token == expected_token,
        None => false,
    }
}

/// Extract CSRF token from request headers.
pub fn extract_csrf_from_headers(request: &tiny_http::Request) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|h| {
            let field_str = h.field.as_str();
            field_str.to_ascii_lowercase() == "x-csrf-token"
        })
        .map(|h| h.value.as_str().to_string())
}

/// Extract CSRF token from request body (form data).
///
/// This parses application/x-www-form-urlencoded data to find the CSRF token field.
pub fn extract_csrf_from_body(body: &[u8]) -> Option<String> {
    let body_str = std::str::from_utf8(body).ok()?;
    
    for pair in body_str.split('&') {
        let parts: Vec<&str> = pair.splitn(2, '=').collect();
        if parts.len() == 2 && parts[0] == CSRF_FIELD_NAME {
            // URL decode the value
            return Some(urldecode(parts[1]));
        }
    }
    
    None
}

/// Simple URL decoder for form data
fn urldecode(encoded: &str) -> String {
    let mut result = String::new();
    let encoded = encoded.replace('+', " ");
    let parts: Vec<&str> = encoded.split('%').collect();
    
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            result.push_str(part);
        } else if part.len() >= 2 {
            match u8::from_str_radix(&part[..2], 16) {
                Ok(byte) => {
                    let rest = &part[2..];
                    result.push(byte as char);
                    result.push_str(rest);
                }
                Err(_) => {
                    result.push('%');
                    result.push_str(part);
                }
            }
        } else {
            result.push('%');
            result.push_str(part);
        }
    }
    
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csrf_token_generation() {
        let token1 = generate_csrf_token();
        let token2 = generate_csrf_token();
        
        assert_ne!(token1, token2);
        assert!(!token1.is_empty());
    }

    #[test]
    fn test_csrf_validation() {
        let token = generate_csrf_token();
        
        assert!(validate_csrf_token(Some(&token), &token));
        assert!(!validate_csrf_token(Some("wrong"), &token));
        assert!(!validate_csrf_token(None, &token));
    }

    #[test]
    fn test_extract_csrf_from_body() {
        let body = b"_csrf_token=abc123&other=value";
        assert_eq!(extract_csrf_from_body(body), Some("abc123".to_string()));
    }

    #[test]
    fn test_extract_csrf_from_body_url_encoded() {
        let body = b"_csrf_token=abc%2B123&other=value";
        assert_eq!(extract_csrf_from_body(body), Some("abc+123".to_string()));
    }

    #[test]
    fn test_extract_csrf_from_body_missing() {
        let body = b"other=value&another=data";
        assert_eq!(extract_csrf_from_body(body), None);
    }
}
