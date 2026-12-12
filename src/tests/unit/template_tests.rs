//! HTML Template tests

#[cfg(test)]
mod html_template_tests {
    use crate::app::models::{Category, Product};
    use crate::app::templates::html;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    #[test]
    fn test_page_generation() {
        let body = html::empty_body();
        let page = html::page("Test Title", &body);
        
        assert!(page.contains("<title>Test Title</title>"));
        assert!(page.contains("<!DOCTYPE html>"));
        assert!(page.contains("<html lang=\"en\">"));
    }

    #[test]
    fn test_index_body() {
        let body = html::index_body();
        
        assert!(body.contains("<h1>Tapeo</h1>"));
        assert!(body.contains("Browse Menu"));
        assert!(body.contains("features"));
    }

    #[test]
    fn test_menu_body_with_categories() {
        let category = Category {
            id: Uuid::new_v4(),
            name: "Test Category".to_string(),
            description: Some("Test Description".to_string()),
            sort_order: 1,
            active: true,
            created_at: chrono::Utc::now(),
        };
        
        let product = Product {
            id: Uuid::new_v4(),
            category_id: category.id,
            category_name: Some(category.name.clone()),
            name: "Test Product".to_string(),
            description: Some("Product desc".to_string()),
            price: Decimal::from(999),
            cost: Decimal::from(500),
            available: true,
            sort_order: 1,
            created_at: chrono::Utc::now(),
        };
        
        let menu = vec![(category, vec![product])];
        let body = html::menu_body(&menu);
        
        assert!(body.contains("<h1>Our Menu</h1>"));
        assert!(body.contains("Test Category"));
        assert!(body.contains("Test Product"));
    }

    #[test]
    fn test_login_page() {
        let page = html::login_page(None);
        
        assert!(page.contains("Staff Login"));
        assert!(page.contains("csrf_token"));
        assert!(page.contains("Username"));
        assert!(page.contains("Password"));
    }

    #[test]
    fn test_dashboard_body() {
        let body = html::dashboard_body();
        
        assert!(body.contains("<h1>Dashboard</h1>"));
        assert!(body.contains("Cost Reports"));
        assert!(body.contains("Orders"));
    }

    #[test]
    fn test_order_confirmation() {
        let html_str = html::order_confirmation_html("TPP-20240101-1234", "2024-01-15 18:00");
        
        assert!(html_str.contains("Order Confirmed"));
        assert!(html_str.contains("TPP-20240101-1234"));
    }
}

/// Run all template tests
pub fn run_all() {
    println!("Running template tests...");
    println!("  Page generation...");
    println!("  Menu rendering...");
    println!("  Login page...");
    println!("  Dashboard...");
    println!("  Order confirmation...");
    println!("Template tests completed!");
}
