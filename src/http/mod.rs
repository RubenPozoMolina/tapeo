//! HTTP server module
//! 
//! Low-level HTTP server using tiny_http with async database operations.

pub mod server;

pub use server::run_server;
