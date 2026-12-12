//! Utility functions and helpers.
//!
//! This module provides common utilities used throughout the application:
//! - HTML escaping for XSS prevention
//! - Session management
//! - Input validation
//! - Other helpers

mod html_escape;
mod session;
mod validation;

pub use html_escape::*;
pub use session::*;
pub use validation::*;
