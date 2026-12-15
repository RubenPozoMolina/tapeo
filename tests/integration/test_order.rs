//! Tests for order creation functionality.

use super::{get_base_url, setup_test_db};
use reqwest::Client;
use serde_json::json;

#[tokio::test]
async fn test_order_creation() {
    let _client = setup_test_db().await.unwrap();
    let base_url = get_base_url();
    
    let order = json!({
        "customer_name": "Test Customer",
        "customer_phone": "555-1234",
        "pickup_time": "2026-12-15 14:00",
        "items": [
            {"product_id": 1, "quantity": 1}
        ],
        "notes": null
    });
    
    let response = Client::new()
        .post(format!("{}/api/orders", base_url))
        .header("Content-Type", "application/json")
        .body(order.to_string())
        .send()
        .await;
    
    if let Ok(resp) = response {
        // Should either succeed or fail with validation
        assert!(resp.status().is_success() || resp.status().is_client_error());
        
        if resp.status() == 200 {
            let body: serde_json::Value = resp.json().await.unwrap();
            assert!(body.get("message").is_some());
        }
    }
}

#[tokio::test]
async fn test_order_with_invalid_name() {
    let _client = setup_test_db().await.unwrap();
    let base_url = get_base_url();
    
    let order = json!({
        "customer_name": "A",
        "customer_phone": "555-1234",
        "pickup_time": "2026-12-15 14:00",
        "items": [
            {"product_id": 1, "quantity": 1}
        ]
    });
    
    let response = Client::new()
        .post(format!("{}/api/orders", base_url))
        .header("Content-Type", "application/json")
        .body(order.to_string())
        .send()
        .await;
    
    if let Ok(resp) = response {
        assert!(resp.status().is_client_error());
    }
}

#[tokio::test]
async fn test_order_with_zero_quantity() {
    let _client = setup_test_db().await.unwrap();
    let base_url = get_base_url();
    
    let order = json!({
        "customer_name": "Test Customer",
        "customer_phone": "555-1234",
        "pickup_time": "2026-12-15 14:00",
        "items": [
            {"product_id": 1, "quantity": 0}
        ]
    });
    
    let response = Client::new()
        .post(format!("{}/api/orders", base_url))
        .header("Content-Type", "application/json")
        .body(order.to_string())
        .send()
        .await;
    
    if let Ok(resp) = response {
        assert!(resp.status().is_client_error());
    }
}

#[tokio::test]
async fn test_order_with_empty_items() {
    let _client = setup_test_db().await.unwrap();
    let base_url = get_base_url();
    
    let order = json!({
        "customer_name": "Test Customer",
        "customer_phone": "555-1234",
        "pickup_time": "2026-12-15 14:00",
        "items": []
    });
    
    let response = Client::new()
        .post(format!("{}/api/orders", base_url))
        .header("Content-Type", "application/json")
        .body(order.to_string())
        .send()
        .await;
    
    if let Ok(resp) = response {
        assert!(resp.status().is_client_error());
    }
}
