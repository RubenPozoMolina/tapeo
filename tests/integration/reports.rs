//! Report and CSV export integration tests.

use super::{TestClient, setup};

#[test]
fn test_cost_report_restricted_to_authenticated() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/admin/reports");
    let status = response.status().as_u16();
    
    assert!(status == 303 || status == 401 || status == 403,
        "Reports should require authentication, got {}", status);
}

#[test]
fn test_cost_report_accessible_after_login() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    client.login(&config.admin_username, &config.admin_password).unwrap();
    
    let response = client.get("/admin/reports");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    assert!(body.contains("Reports") || body.contains("report"));
}

#[test]
fn test_cost_report_shows_totals() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    client.login(&config.admin_username, &config.admin_password).unwrap();
    
    let response = client.get("/admin/reports");
    let body = response.text().unwrap();
    
    // Should contain report structure
    assert!(body.contains("Cost") || body.contains("Revenue") || body.contains("Margin") ||
            body.contains("cost") || body.contains("revenue") || body.contains("margin"));
}

#[test]
fn test_csv_export_restricted_to_authenticated() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/admin/csv?start=2024-01-01&end=2024-12-31");
    let status = response.status().as_u16();
    
    assert!(status == 303 || status == 401 || status == 403,
        "CSV export should require authentication, got {}", status);
}

#[test]
fn test_csv_export_returns_csv_format() {
    let (config, _db) = setup();
    let config2 = config.clone();
    let client = TestClient::new(config2.clone());
    
    client.login(&config.admin_username, &config.admin_password).unwrap();
    
    let response = client.get("/admin/csv?start=2024-01-01&end=2024-12-31");
    assert_eq!(response.status().as_u16(), 200);
    
    // Check content type
    let content_type = response.headers()
        .get("Content-Type")
        .map(|v| v.to_str().unwrap())
        .unwrap_or("");
    
    assert!(content_type.contains("csv") || content_type.contains("text"),
        "CSV should have text content type, got {}", content_type);
}

#[test]
fn test_orders_page_restricted_to_authenticated() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/admin/orders");
    let status = response.status().as_u16();
    
    assert!(status == 303 || status == 401 || status == 403,
        "Orders should require authentication, got {}", status);
}

#[test]
fn test_orders_page_accessible_after_login() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    client.login(&config.admin_username, &config.admin_password).unwrap();
    
    let response = client.get("/admin/orders");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    assert!(body.contains("Orders") || body.contains("orders"));
}

#[test]
fn test_status_update_restricted_to_authenticated() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let body = "order_id=1&status=preparing";
    let response = client.post("/admin/status", body);
    let status = response.status().as_u16();
    
    assert!(status == 303 || status == 401 || status == 403,
        "Status update should require authentication, got {}", status);
}
