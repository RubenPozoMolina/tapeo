//! Application layer
//! 
//! Contains business logic, routes, handlers, and services.

pub mod routes;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod services;
pub mod templates;
pub mod error;

pub use error::AppError;
