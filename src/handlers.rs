//! HTTP request handlers.
//!
//! This module contains all the request routing and handler functions
//! for both public and private areas of the application.

pub mod server;
pub mod public;
pub mod private;
mod static_files;

pub use server::run;