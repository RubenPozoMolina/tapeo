//! Tapeo — take-away food ordering application.
//!
//! Public area: customers browse the menu, build a cart and place an order.
//! Private area: staff authenticate to obtain cost reports and manage orders.
//!
//! The HTTP server is built directly on `tiny_http` (no web framework).
//! Database access is parameterized-only against PostgreSQL.

pub mod config;
pub mod error;
pub mod handlers_admin;
pub mod handlers_products;
pub mod handlers_public;
pub mod logging;
pub mod migrate;
pub mod model;
pub mod repository;
pub mod router;
pub mod runtime;
pub mod security;
pub mod server;
pub mod service;
pub mod session;
pub mod template;
pub mod validation;
pub mod web;

/// Convenience alias used throughout the crate.
pub type AppResult<T> = Result<T, crate::error::AppError>;