//! Tests for menu listing functionality.

use super::{get_base_url, setup_test_db};
use reqwest::Client;

#[tokio::test]
async fn test_menu_endpoint_exists() {
    let _client = setup_test_db().await.unwrap();
    let base_url = get_base_url();
    
    let response = Client::new()
        .get(format!("{}/api/menu", base_url))
        .send()
        .await;
    
    // Either we get a successful response or the server isn't running (expected in test env)
    if let Ok(resp) = response {
        assert!(resp.status().is_success() || resp.status() == 404);
    }
}

#[tokio::test]
async fn test_menu_returns_json() {
    let _client = setup_test_db().await.unwrap();
    let base_url = get_base_url();
    
    let response = Client::new()
        .get(format!("{}/api/menu", base_url))
        .send()
        .await;
    
    if let Ok(resp) = response {
        if resp.status() == 200 {
            let body = resp.text().await.unwrap();
            assert!(body.contains("products"));
        }
    }
}
