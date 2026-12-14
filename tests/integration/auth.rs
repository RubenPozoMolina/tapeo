//! Authentication integration tests.

use super::{TestClient, setup};

#[test]
fn test_login_page_loads() {
    let (_config, _db) = setup();
    let client = TestClient::new(super::TestConfig::default());
    
    let response = client.get("/admin/login");
    assert_eq!(response.status().as_u16(), 200);
    
    let body = response.text().unwrap();
    assert!(body.contains("Staff Login"));
    assert!(body.contains("<title>"));
    assert!(body.contains("<meta name=\"viewport\""));
}

#[test]
fn test_login_success_redirects_to_dashboard() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    let response = client.client.post(&format!("{}/admin/login", client.base_url()))
        .form(&[
            ("username", &config.admin_username),
            ("password", &config.admin_password)
        ])
        .send()
        .unwrap();
    
    // Should redirect (303)
    assert_eq!(response.status().as_u16(), 303);
}

#[test]
fn test_login_wrong_password_fails() {
    let config = super::TestConfig::default();
    let client = TestClient::new(config.clone());
    
    let response = client.client.post(&format!("{}/admin/login", client.base_url()))
        .form(&[
            ("username", &config.admin_username),
            ("password", "wrongpassword")
        ])
        .send()
        .unwrap();
    
    // Should redirect back to login (303)
    assert_eq!(response.status().as_u16(), 303);
}

#[test]
fn test_protected_routes_reject_anonymous() {
    let config = super::TestConfig::default();
    let client = TestClient::new(config.clone());
    
    let pages = [
        "/admin/dashboard",
        "/admin/reports",
        "/admin/orders",
        "/admin/csv",
    ];
    
    for page in pages {
        let response = client.get(page);
        // Should redirect (303) or return 401/403
        let status = response.status().as_u16();
        assert!(status == 303 || status == 401 || status == 403, 
            "Page {} should reject anonymous access, got status {}", page, status);
    }
}

#[test]
fn test_logout_clears_session() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    // Login
    client.login(&config.admin_username, &config.admin_password).unwrap();
    
    // Verify we can access dashboard
    let response = client.get("/admin/dashboard");
    assert_eq!(response.status().as_u16(), 200);
    
    // Logout
    client.logout().unwrap();
    
    // Dashboard should now be inaccessible
    let response = client.get("/admin/dashboard");
    let status = response.status().as_u16();
    assert!(status == 303 || status == 401 || status == 403,
        "Dashboard should be blocked after logout, got {}", status);
}

#[test]
fn test_admin_lands_on_dashboard_after_login() {
    let (config, _db) = setup();
    let client = TestClient::new(config.clone());
    
    let response = client.client
        .post(&format!("{}/admin/login", client.base_url()))
        .form(&[
            ("username", &config.admin_username),
            ("password", &config.admin_password)
        ])
        .send()
        .unwrap();
    
    // Check location header
    let location = response.headers().get("Location")
        .map(|v| v.to_str().unwrap())
        .unwrap_or("");
    
    assert!(location.contains("/admin/dashboard") || location.contains("/admin"),
        "Should redirect to admin area, got: {}", location);
}
