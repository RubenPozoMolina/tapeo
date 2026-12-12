//! Security module
//! 
//! Provides password hashing, CSRF protection, session token generation, and HTML escaping.

pub mod hash;
pub mod csrf;
pub mod cookies;

pub use hash::{hash_password, verify_password};
pub use csrf::{generate_csrf_token, validate_csrf_token, escape_html};
pub use cookies::{generate_session_token, generate_secure_token, calculate_session_expiry, CookieConfig};

