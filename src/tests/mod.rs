//! Tapeo Application Test Suite
//! 
//! This module contains all tests for the Tapeo application.
//! Run with: cargo test --all-features
//! Run integration tests only: cargo test --features integration-tests

pub mod unit;

#[cfg(feature = "integration-tests")]
pub mod integration;

#[cfg(test)]
mod common {
    use chrono::Utc;

    /// Generate a test email
    pub fn test_email() -> String {
        format!("test_{}@example.com", Utc::now().timestamp())
    }

    /// Generate a test password
    pub fn test_password() -> &'static str {
        "TestPassword123!"
    }
}
