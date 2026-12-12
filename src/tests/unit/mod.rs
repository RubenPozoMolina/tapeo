//! Unit tests for Tapeo application components

pub mod security_tests;
pub mod config_tests;
pub mod template_tests;
pub mod validation_tests;
pub mod service_tests;
pub mod model_tests;

/// Run all unit tests
pub fn run_all() {
    println!("Running unit tests...");
    security_tests::run_all();
    config_tests::run_all();
    template_tests::run_all();
    validation_tests::run_all();
    service_tests::run_all();
    model_tests::run_all();
    println!("All unit tests completed!");
}
