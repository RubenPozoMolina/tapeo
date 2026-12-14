//! Integration tests for the Tapeo application
//! 
//! These tests run against the actual running application.
//! Start the application first with: cargo run --release
//! Then run tests with: cargo test --test integration

mod integration;

#[cfg(test)]
mod menu_tests {
    use reqwest::blocking::Client;

    #[test]
    fn test_health_check() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/health").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        assert!(body.contains(r#""status":"ok""#));
    }

    #[test]
    fn test_homepage_loads() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        
        assert!(body.contains("<!DOCTYPE html>"));
        assert!(body.contains("Welcome to Tapeo"));
        assert!(body.contains("View Menu"));
    }

    #[test]
    fn test_menu_page_loads() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/menu").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        
        assert!(body.contains("Our Menu"));
        assert!(body.contains("Add to Cart"));
        assert!(body.contains("product-card") || body.contains("product"));
    }

    #[test]
    fn test_staff_link_present() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        
        assert!(body.contains("Staff") || body.contains("staff"));
    }

    #[test]
    fn test_static_css_loads() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/assets/css/main.css").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        assert!(!body.is_empty());
    }

    #[test]
    fn test_static_js_loads() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/assets/js/main.js").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        assert!(!body.is_empty());
    }
}

#[cfg(test)]
mod auth_tests {
    use reqwest::blocking::Client;
    use reqwest::blocking::ClientBuilder;

    #[test]
    fn test_admin_login_page_loads() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/admin/login").send().unwrap();
        
        assert_eq!(response.status(), 200);
        let body = response.text().unwrap();
        
        assert!(body.contains("Staff Login"));
    }

    #[test]
    fn test_protected_route_requires_auth() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/admin/").send().unwrap();
        
        // Should redirect or return 401/403
        let status = response.status().as_u16();
        assert!(status == 301 || status == 302 || status == 401 || status == 403 || status == 404);
    }

    #[test]
    fn test_login_with_wrong_password_fails() {
        let client = ClientBuilder::new()
            .cookie_store(true)
            .build()
            .unwrap();
        
        let response = client
            .post("http://localhost:8080/admin/login")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body("username=admin&password=wrongpassword123")
            .send()
            .unwrap();
        
        assert!(response.status().is_client_error());
    }

    #[test]
    fn test_reports_page_requires_auth() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/admin/reports/cost").send().unwrap();
        
        let status = response.status().as_u16();
        assert!(status == 301 || status == 302 || status == 401 || status == 403 || status == 404);
    }

    #[test]
    fn test_csv_export_requires_auth() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/admin/reports/export.csv").send().unwrap();
        
        let status = response.status().as_u16();
        assert!(status == 301 || status == 302 || status == 401 || status == 403 || status == 404);
    }
}

#[cfg(test)]
mod look_and_feel_tests {
    use reqwest::blocking::Client;

    #[test]
    fn test_pages_are_valid_html() {
        let client = Client::new();
        let pages = vec!["/", "/menu", "/admin/login"];
        
        for page in pages {
            let response = client.get(&format!("http://localhost:8080{}", page)).send().unwrap();
            let body = response.text().unwrap();
            
            assert!(body.contains("<!DOCTYPE html>") || body.contains("<html"), 
                "Page {} should have valid HTML", page);
            assert!(body.contains("<head>"), "Page {} should have head", page);
            assert!(body.contains("<body"), "Page {} should have body", page);
        }
    }

    #[test]
    fn test_pages_have_viewport_meta() {
        let client = Client::new();
        
        let pages = vec!["/", "/menu", "/admin/login"];
        for page in pages {
            let response = client.get(&format!("http://localhost:8080{}", page)).send().unwrap();
            let body = response.text().unwrap();
            
            assert!(body.contains("viewport"), 
                "Page {} should have viewport meta tag", page);
        }
    }

    #[test]
    fn test_css_has_design_system() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/assets/css/main.css").send().unwrap();
        let body = response.text().unwrap();
        
        assert!(body.contains("color") || body.contains("space") || body.contains("--"),
            "CSS should have design system variables");
    }

    #[test]
    fn test_response_has_correct_content_types() {
        let client = Client::new();
        
        // CSS should be text/css
        let css_response = client.get("http://localhost:8080/assets/css/main.css").send().unwrap();
        assert!(css_response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("text/css"));
        
        // JS should be application/javascript
        let js_response = client.get("http://localhost:8080/assets/js/main.js").send().unwrap();
        assert!(js_response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("application/javascript"));
    }

    #[test]
    fn test_error_page_for_missing_page() {
        let client = Client::new();
        let response = client.get("http://localhost:8080/nonexistent").send().unwrap();
        
        assert_eq!(response.status().as_u16(), 404);
    }
}
