//! Data models for the Tapeo application.
//!
//! This module defines all the domain types used throughout the application,
//! including user, product, order, and report-related structures.

mod user;
mod product;
mod order;
// report module is defined but items are used in handlers/private.rs
#[allow(dead_code)]
mod report;

pub use user::*;
pub use product::*;
pub use order::*;
// Report types are used directly from the report module in private handlers
