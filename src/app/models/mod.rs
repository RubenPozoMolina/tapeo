//! Domain models
//! 
//! Core data structures representing business entities.

pub mod user;
pub mod product;
pub mod order;
pub mod session;
pub mod report;

// Re-export main types for convenience
pub use user::User;
pub use product::{Category, Product};
pub use order::{Order, OrderItem, OrderStatus, CreateOrderRequest, UpdateOrderStatusRequest};
pub use session::Session;
pub use report::{ReportSummary, ReportDay, ReportProduct, ReportCategory, FullReport};
