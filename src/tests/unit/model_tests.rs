//! Model unit tests
//! These tests verify the behavior of domain models.

#[cfg(test)]
mod product_tests {
    use crate::app::models::Product;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    #[test]
    fn test_product_margin_percentage() {
        let product = Product {
            id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            category_name: Some("Test".to_string()),
            name: "Test Product".to_string(),
            description: None,
            price: Decimal::from(100),
            cost: Decimal::from(60),
            available: true,
            sort_order: 1,
            created_at: chrono::Utc::now(),
        };

        // Margin should be (100 - 60) / 100 * 100 = 40%
        let margin_pct = product.margin_percentage();
        assert_eq!(margin_pct, Decimal::from(40));
    }

    #[test]
    fn test_product_margin_amount() {
        let product = Product {
            id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            category_name: Some("Test".to_string()),
            name: "Test Product".to_string(),
            description: None,
            price: Decimal::from(100),
            cost: Decimal::from(60),
            available: true,
            sort_order: 1,
            created_at: chrono::Utc::now(),
        };

        let margin = product.margin_amount();
        assert_eq!(margin, Decimal::from(40));
    }

    #[test]
    fn test_product_zero_price() {
        let product = Product {
            id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            category_name: Some("Test".to_string()),
            name: "Free Product".to_string(),
            description: None,
            price: Decimal::ZERO,
            cost: Decimal::from(10),
            available: true,
            sort_order: 1,
            created_at: chrono::Utc::now(),
        };

        // Division by zero should return zero
        let margin_pct = product.margin_percentage();
        assert_eq!(margin_pct, Decimal::ZERO);
    }

    #[test]
    fn test_product_is_available() {
        let available = Product {
            id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            category_name: None,
            name: "Available".to_string(),
            description: None,
            price: Decimal::from(10),
            cost: Decimal::from(5),
            available: true,
            sort_order: 1,
            created_at: chrono::Utc::now(),
        };

        let unavailable = Product {
            id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            category_name: None,
            name: "Unavailable".to_string(),
            description: None,
            price: Decimal::from(10),
            cost: Decimal::from(5),
            available: false,
            sort_order: 1,
            created_at: chrono::Utc::now(),
        };

        assert!(available.available);
        assert!(!unavailable.available);
    }
}

#[cfg(test)]
mod order_status_tests {
    use crate::app::models::OrderStatus;
    use std::str::FromStr;

    #[test]
    fn test_status_display() {
        assert_eq!(OrderStatus::Received.to_string(), "received");
        assert_eq!(OrderStatus::Preparing.to_string(), "preparing");
        assert_eq!(OrderStatus::Ready.to_string(), "ready");
        assert_eq!(OrderStatus::Delivered.to_string(), "delivered");
        assert_eq!(OrderStatus::Cancelled.to_string(), "cancelled");
    }

    #[test]
    fn test_status_from_str() {
        assert_eq!(OrderStatus::from_str("received"), Ok(OrderStatus::Received));
        assert_eq!(OrderStatus::from_str("RECEIVED"), Ok(OrderStatus::Received));
        assert_eq!(OrderStatus::from_str("preparing"), Ok(OrderStatus::Preparing));
        assert_eq!(OrderStatus::from_str("ready"), Ok(OrderStatus::Ready));
        assert_eq!(OrderStatus::from_str("delivered"), Ok(OrderStatus::Delivered));
        assert_eq!(OrderStatus::from_str("cancelled"), Ok(OrderStatus::Cancelled));
        assert!(OrderStatus::from_str("invalid").is_err());
    }

    #[test]
    fn test_status_clone() {
        let status = OrderStatus::Received;
        let cloned = status.clone();
        assert_eq!(status, cloned);
    }

    #[test]
    fn test_status_copy() {
        let status1 = OrderStatus::Preparing;
        // Copy should work since it's Copy
        let status2 = status1;
        assert_eq!(status1, status2);
    }
}

#[cfg(test)]
mod order_item_tests {
    use crate::app::models::OrderItem;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    #[test]
    fn test_line_total() {
        let item = OrderItem {
            id: Uuid::new_v4(),
            order_id: Uuid::new_v4(),
            product_id: Uuid::new_v4(),
            product_name: Some("Burger".to_string()),
            quantity: 3,
            unit_price: Decimal::from(10),
            unit_cost: Decimal::from(6),
            created_at: chrono::Utc::now(),
        };

        assert_eq!(item.line_total(), Decimal::from(30));
    }

    #[test]
    fn test_line_cost() {
        let item = OrderItem {
            id: Uuid::new_v4(),
            order_id: Uuid::new_v4(),
            product_id: Uuid::new_v4(),
            product_name: Some("Burger".to_string()),
            quantity: 3,
            unit_price: Decimal::from(10),
            unit_cost: Decimal::from(6),
            created_at: chrono::Utc::now(),
        };

        assert_eq!(item.line_cost(), Decimal::from(18));
    }

    #[test]
    fn test_line_with_quantity_one() {
        let item = OrderItem {
            id: Uuid::new_v4(),
            order_id: Uuid::new_v4(),
            product_id: Uuid::new_v4(),
            product_name: Some("Pizza".to_string()),
            quantity: 1,
            unit_price: Decimal::from(15),
            unit_cost: Decimal::from(8),
            created_at: chrono::Utc::now(),
        };

        assert_eq!(item.line_total(), Decimal::from(15));
        assert_eq!(item.line_cost(), Decimal::from(8));
    }
}

#[cfg(test)]
mod report_tests {
    use crate::app::models::report::ReportSummary;
    use rust_decimal::Decimal;
    use chrono::NaiveDate;

    #[test]
    fn test_report_summary_creation() {
        let summary = ReportSummary {
            from_date: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            to_date: NaiveDate::from_ymd_opt(2024, 1, 31).unwrap(),
            total_revenue: Decimal::from(1000),
            total_cost: Decimal::from(600),
            total_margin: Decimal::from(400),
            margin_percentage: Decimal::from(40),
            order_count: 10,
        };

        assert_eq!(summary.order_count, 10);
        assert_eq!(summary.total_revenue, Decimal::from(1000));
        assert_eq!(summary.total_margin, Decimal::from(400));
    }

    #[test]
    fn test_report_day() {
        use crate::app::models::report::ReportDay;

        let day = ReportDay {
            date: NaiveDate::from_ymd_opt(2024, 1, 15).unwrap(),
            revenue: Decimal::from(200),
            cost: Decimal::from(120),
            margin: Decimal::from(80),
            order_count: 2,
        };

        assert_eq!(day.order_count, 2);
    }
}

/// Run all model tests - placeholder, actual tests are in #[test] functions
pub fn run_all() {
    println!("Running model tests...");
    println!("  Product margin calculations...");
    println!("  Order status handling...");
    println!("  Order item calculations...");
    println!("  Report generation...");
    println!("Model tests completed!");
}
