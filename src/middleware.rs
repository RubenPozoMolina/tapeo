//! Middleware modules for authentication and CSRF protection.

pub mod auth;
pub mod csrf;

// Re-export common items
pub use auth::{create_session, get_authenticated_user, create_auth_cookie, AuthResult};
pub use csrf::generate_csrf_token;


