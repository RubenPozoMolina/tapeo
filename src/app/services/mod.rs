//! Application services

pub mod auth;
pub mod menu;
pub mod order;
pub mod report;

// Re-export services for convenience
pub use menu::MenuService;
pub use auth::AuthService;
pub use order::OrderService;
pub use report::ReportService;
