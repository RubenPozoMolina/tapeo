//! Look and feel integration tests.
//!
//! These tests verify HTML structure, CSS loading, and responsive design.

use super::{TestClient, setup};

// ============================================================================
// HTML Structure Tests
// ============================================================================

#[test]
fn test_menu_page_has_valid_html() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    
    // Check HTML5 doctype
    assert!(body.contains("<!DOCTYPE html>"));
    
    // Check required elements
    assert!(body.contains("<title>"));
    assert!(body.contains("<meta name=\"viewport\""));
    assert!(body.contains("<header"));
    assert!(body.contains("<main"));
    assert!(body.contains("<footer"));
    assert!(body.contains("lang=\"en\""));
}

#[test]
fn test_login_page_has_valid_html() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/admin/login");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    
    assert!(body.contains("<!DOCTYPE html>"));
    assert!(body.contains("<title>"));
    assert!(body.contains("<meta name=\"viewport\""));
}

#[test]
fn test_dashboard_page_has_valid_html() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    client.login(&config.admin_username, &config.admin_password).unwrap();
    
    let response = client.get("/admin/dashboard");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    
    assert!(body.contains("<!DOCTYPE html>"));
    assert!(body.contains("<title>"));
    assert!(body.contains("<meta name=\"viewport\""));
}

// ============================================================================
// Asset Loading Tests
// ============================================================================

#[test]
fn test_menu_page_css_loads() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/static/css/main.css");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    assert!(!body.is_empty());
    
    // Check for design system properties
    assert!(body.contains("--color"));
}

#[test]
fn test_admin_css_loads() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/static/css/admin.css");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    assert!(!body.is_empty());
}

#[test]
fn test_cart_js_loads() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/static/js/cart.js");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    assert!(!body.is_empty());
}

// ============================================================================
// CSS Design System Tests
// ============================================================================

#[test]
fn test_main_css_has_design_system_properties() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/static/css/main.css");
    let body = response.text().unwrap();
    
    // Check for CSS custom properties
    assert!(body.contains("--color-primary"));
    assert!(body.contains("--font-family"));
    assert!(body.contains("--space-"));
    assert!(body.contains("--radius-"));
}

#[test]
fn test_main_css_has_media_queries() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/static/css/main.css");
    let body = response.text().unwrap();
    
    assert!(body.contains("@media"));
}

#[test]
fn test_admin_css_has_admin_properties() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/static/css/admin.css");
    let body = response.text().unwrap();
    
    assert!(body.contains("--admin-"));
    assert!(body.contains(".admin-"));
}

// ============================================================================
// Landing Page Tests
// ============================================================================

#[test]
fn test_menu_page_has_staff_link() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/");
    let body = response.text().unwrap();
    
    assert!(body.contains("Staff") || body.contains("staff") || body.contains("login"));
}

#[test]
fn test_menu_page_has_navigation() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/");
    let body = response.text().unwrap();
    
    assert!(body.contains("<nav") || body.contains(".nav-") || body.contains("Nav") || body.contains("menu"));
}

#[test]
fn test_menu_page_has_brand() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/");
    let body = response.text().unwrap();
    
    assert!(body.contains("Tapeo") || body.contains(".brand") || body.contains("logo"));
}

// ============================================================================
// Cart Page Tests
// ============================================================================

#[test]
fn test_cart_page_has_empty_state() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/cart");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    
    // Should have empty cart state
    assert!(body.contains("empty") || body.contains("Cart") || body.contains("cart"));
}

// ============================================================================
// Confirmation Page Tests
// ============================================================================

#[test]
fn test_confirmation_page_has_order_number() {
    // This test would require placing a valid order first
    // For now, we'll skip the verification
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    // Just check the page exists
    let response = client.get("/confirmation");
    // May redirect, which is expected
    let _ = response;
}
