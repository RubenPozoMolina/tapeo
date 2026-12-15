//! Unit tests that don't require a database connection.

use tapeo::models::{CreateOrder, OrderItemInput};

/// Test valid order structure deserializes correctly.
#[test]
fn test_order_deserialization() {
    let json = r#"{
        "customer_name": "Test Customer",
        "customer_phone": "555-1234",
        "pickup_time": "2026-12-15 14:00",
        "items": [
            {"product_id": 1, "quantity": 2},
            {"product_id": 2, "quantity": 1}
        ],
        "notes": "Extra spicy"
    }"#;

    let order: CreateOrder = serde_json::from_str(json).unwrap();
    
    assert_eq!(order.customer_name, "Test Customer");
    assert_eq!(order.customer_phone, "555-1234");
    assert_eq!(order.items.len(), 2);
    assert_eq!(order.items[0].product_id, 1);
    assert_eq!(order.items[0].quantity, 2);
    assert_eq!(order.notes, Some("Extra spicy".to_string()));
}

/// Test order with null notes deserializes correctly.
#[test]
fn test_order_deserialization_null_notes() {
    let json = r#"{
        "customer_name": "Test Customer",
        "customer_phone": "555-1234",
        "pickup_time": "2026-12-15 14:00",
        "items": [
            {"product_id": 1, "quantity": 1}
        ],
        "notes": null
    }"#;

    let order: CreateOrder = serde_json::from_str(json).unwrap();
    
    assert_eq!(order.customer_name, "Test Customer");
    assert!(order.notes.is_none());
}

/// Test order serialization works.
#[test]
fn test_order_serialization() {
    let order = CreateOrder {
        customer_name: "Test Customer".to_string(),
        customer_phone: "555-1234".to_string(),
        pickup_time: "2026-12-15 14:00".to_string(),
        items: vec![
            OrderItemInput { product_id: 1, quantity: 1 }
        ],
        notes: None,
    };

    let json = serde_json::to_string(&order).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    
    assert_eq!(parsed["customer_name"], "Test Customer");
    assert_eq!(parsed["items"][0]["product_id"], 1);
    assert_eq!(parsed["items"][0]["quantity"], 1);
}

/// Test invalid JSON returns error.
#[test]
fn test_invalid_json_returns_error() {
    let json = r#"{"broken json}"#;
    let result: Result<CreateOrder, _> = serde_json::from_str(json);
    
    assert!(result.is_err());
}

/// Test missing required fields returns error.
#[test]
fn test_missing_required_fields_returns_error() {
    let json = r#"{"items": []}"#;
    let result: Result<CreateOrder, _> = serde_json::from_str(json);
    
    assert!(result.is_err());
}
