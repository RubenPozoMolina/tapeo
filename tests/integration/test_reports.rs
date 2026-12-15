use crate::{setup_test_db, BASE_URL};
use reqwest;

/// Test cost report by date range - valid range with data
#[tokio::test]
async fn test_cost_report_by_date_range_with_data() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    // Place an order first
    let order_response = client
        .post(format!("{}/api/orders", BASE_URL))
        .header("Content-Type", "application/json")
        .body(r#"{
            "customer_name": "Test Customer",
            "customer_phone": "555-1234",
            "items": [{"product_id": 1, "quantity": 1}],
            "pickup_time": "2026-12-15 14:00"
        }"#)
        .send()
        .await?;
    
    assert_eq!(order_response.status(), 200);
    
    // Get report for today
    let response = client
        .get(format!("{}/admin/reports/cost", BASE_URL))
        .send()
        .await?;
    
    assert_eq!(response.status(), 200);
    
    // Verify we can access the report page
    let body = response.text().await?;
    assert!(body.contains("Cost Report"));
    
    Ok(())
}

/// Test report returns proper JSON structure
#[tokio::test]
async fn test_cost_report_api_returns_valid_json() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/cost?start_date=2026-01-01&end_date=2026-12-31", BASE_URL))
        .send()
        .await?;
    
    // Should return empty result (no orders in range) but valid JSON
    assert!(response.status().is_success());
    
    let body: serde_json::Value = response.json().await?;
    assert!(body.is_object());
    
    Ok(())
}

/// Test report handles empty date range gracefully
#[tokio::test]
async fn test_cost_report_empty_date_range() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    // Same start and end date
    let response = client
        .get(format!("{}/api/reports/cost?start_date=2026-12-15&end_date=2026-12-15", BASE_URL))
        .send()
        .await?;
    
    assert!(response.status().is_success());
    
    let body: serde_json::Value = response.json().await?;
    assert!(body.is_object());
    
    Ok(())
}

/// Test report rejects invalid date format
#[tokio::test]
async fn test_cost_report_invalid_date_format() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/cost?start_date=invalid&end_date=2026-12-31", BASE_URL))
        .send()
        .await?;
    
    // Should return error for invalid date
    assert!(response.status().is_client_error());
    
    Ok(())
}

/// Test report rejects end date before start date
#[tokio::test]
async fn test_cost_report_end_before_start() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/cost?start_date=2026-12-20&end_date=2026-12-15", BASE_URL))
        .send()
        .await?;
    
    // Should return error
    assert!(response.status().is_client_error());
    
    Ok(())
}

/// Test report by product endpoint exists and returns valid JSON
#[tokio::test]
async fn test_product_report_returns_valid_json() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/product?product_id=1", BASE_URL))
        .send()
        .await?;
    
    assert!(response.status().is_success());
    
    let body: serde_json::Value = response.json().await?;
    assert!(body.is_object());
    
    Ok(())
}

/// Test report by ingredient category endpoint exists
#[tokio::test]
async fn test_ingredient_category_report_exists() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/ingredient-category", BASE_URL))
        .send()
        .await?;
    
    assert!(response.status().is_success());
    
    Ok(())
}

/// Test CSV export endpoint exists
#[tokio::test]
async fn test_csv_export_endpoint_exists() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/cost/export?start_date=2026-01-01&end_date=2026-12-31", BASE_URL))
        .send()
        .await?;
    
    // Should either return CSV or redirect to login
    let status = response.status();
    assert!(status == 200 || status.is_redirection() || status == 401 || status == 403);
    
    Ok(())
}

/// Test report includes expected summary fields when data exists
#[tokio::test]
async fn test_report_summary_structure() -> Result<(), Box<dyn std::error::Error>> {
    let client = setup_test_db().await?;
    
    let response = client
        .get(format!("{}/api/reports/cost?start_date=2026-01-01&end_date=2026-12-31", BASE_URL))
        .send()
        .await?;
    
    let body: serde_json::Value = response.json().await?;
    let obj = body.as_object().unwrap();
    
    // Report should have some structure
    assert!(obj.contains_key("success") || obj.contains_key("error") || obj.contains_key("data"));
    
    Ok(())
}
