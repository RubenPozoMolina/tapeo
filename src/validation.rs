//! Server-side validation of customer order submissions.
//!
//! Validation is authoritative: prices are never taken from the client and
//! every rule here is enforced before touching the database.

use crate::error::{AppError, ValidationError};
use crate::model::OrderSubmission;

/// Maximum number of distinct products per order line.
const MAX_LINES: usize = 50;
/// Maximum quantity per line.
const MAX_QUANTITY_PER_LINE: i32 = 100;
/// Maximum length of the customer notes.
const MAX_NOTES_LEN: usize = 1000;

/// Validates an order submission.
///
/// `available_products` maps product id → availability flag, taken from the
/// database. Returns `Ok(())` when the order is valid, otherwise a
/// [`AppError::Validation`] collecting **all** field errors.
pub fn validate_order(
    submission: &OrderSubmission,
    available_products: &std::collections::HashMap<i32, bool>,
) -> Result<(), AppError> {
    let mut errors: Vec<ValidationError> = Vec::new();

    validate_customer_name(&submission.customer_name, &mut errors);
    validate_customer_phone(&submission.customer_phone, &mut errors);
    validate_pickup_time(&submission.pickup_time, &mut errors);
    if submission.notes.trim().len() > MAX_NOTES_LEN {
        errors.push(field_error("notes", "notes must be at most 1000 characters"));
    }
    validate_items(&submission.items, available_products, &mut errors);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Validates the customer name: non-empty after trimming, at most 200 chars.
pub fn validate_customer_name(name: &str, errors: &mut Vec<ValidationError>) {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        errors.push(field_error("customer_name", "name is required"));
    } else if trimmed.chars().count() > 200 {
        errors.push(field_error("customer_name", "name must be at most 200 characters"));
    }
}

/// Validates the phone number: 7 to 15 digits, allowing spaces, dashes,
/// parentheses, plus signs and dots as formatting characters.
pub fn validate_customer_phone(phone: &str, errors: &mut Vec<ValidationError>) {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    let allowed_separators = phone
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '(' | ')' | '+' | '.'));
    if !allowed_separators || digits.len() < 7 || digits.len() > 15 {
        errors.push(field_error("customer_phone", "enter a valid phone number (7-15 digits)"));
    }
}

/// Validates that the pickup time parses and is strictly in the future
/// (and not more than 60 days ahead).
pub fn validate_pickup_time(pickup_time: &str, errors: &mut Vec<ValidationError>) {
    let Some(parsed) = crate::repository::parse_timestamp(pickup_time) else {
        errors.push(field_error("pickup_time", "choose a valid pickup time"));
        return;
    };
    let now = chrono::Utc::now();
    if parsed <= now {
        errors.push(field_error("pickup_time", "pickup time must be in the future"));
    } else if parsed > now + chrono::Duration::days(60) {
        errors.push(field_error("pickup_time", "pickup time must be within 60 days"));
    }
}

/// Validates order lines: at least one, at most MAX_LINES, quantities in
/// range, and every referenced product exists and is available.
pub fn validate_items(
    items: &[crate::model::OrderItemInput],
    available_products: &std::collections::HashMap<i32, bool>,
    errors: &mut Vec<ValidationError>,
) {
    if items.is_empty() {
        errors.push(field_error("items", "your cart is empty"));
        return;
    }
    if items.len() > MAX_LINES {
        errors.push(field_error("items", "too many different products in one order"));
        return;
    }
    for item in items {
        if item.quantity < 1 || item.quantity > MAX_QUANTITY_PER_LINE {
            errors.push(field_error(
                "items",
                &format!("quantity for product {} must be between 1 and {}", item.product_id, MAX_QUANTITY_PER_LINE),
            ));
            continue;
        }
        match available_products.get(&item.product_id) {
            None => errors.push(field_error(
                "items",
                &format!("product {} does not exist", item.product_id),
            )),
            Some(false) => errors.push(field_error(
                "items",
                &format!("product {} is not available", item.product_id),
            )),
            Some(true) => {}
        }
    }
}

fn field_error(field: &str, message: &str) -> ValidationError {
    ValidationError {
        field: field.to_string(),
        message: message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn available() -> HashMap<i32, bool> {
        let mut map = HashMap::new();
        map.insert(1, true);
        map.insert(2, false);
        map
    }

    fn valid_submission() -> OrderSubmission {
        OrderSubmission {
            customer_name: "Alice".into(),
            customer_phone: "+34 600 123 456".into(),
            pickup_time: (chrono::Utc::now() + chrono::Duration::hours(2))
                .format("%Y-%m-%dT%H:%M")
                .to_string(),
            notes: String::new(),
            items: vec![crate::model::OrderItemInput {
                product_id: 1,
                quantity: 2,
            }],
        }
    }

    #[test]
    fn accepts_valid_order() {
        assert!(validate_order(&valid_submission(), &available()).is_ok());
    }

    #[test]
    fn rejects_empty_name() {
        let mut submission = valid_submission();
        submission.customer_name = "   ".into();
        assert!(validate_order(&submission, &available()).is_err());
    }

    #[test]
    fn rejects_invalid_phone() {
        let mut submission = valid_submission();
        submission.customer_phone = "12345".into();
        assert!(validate_order(&submission, &available()).is_err());
        submission.customer_phone = "abc".into();
        assert!(validate_order(&submission, &available()).is_err());
    }

    #[test]
    fn rejects_past_pickup_time() {
        let mut submission = valid_submission();
        submission.pickup_time = "2020-01-01T10:00".into();
        assert!(validate_order(&submission, &available()).is_err());
    }

    #[test]
    fn rejects_unavailable_and_unknown_products() {
        let mut submission = valid_submission();
        submission.items = vec![crate::model::OrderItemInput {
            product_id: 2, // unavailable
            quantity: 1,
        }];
        assert!(validate_order(&submission, &available()).is_err());

        submission.items = vec![crate::model::OrderItemInput {
            product_id: 999, // unknown
            quantity: 1,
        }];
        assert!(validate_order(&submission, &available()).is_err());
    }

    #[test]
    fn rejects_bad_quantities_and_empty_cart() {
        let mut submission = valid_submission();
        submission.items = vec![crate::model::OrderItemInput {
            product_id: 1,
            quantity: 0,
        }];
        assert!(validate_order(&submission, &available()).is_err());

        submission.items = vec![];
        assert!(validate_order(&submission, &available()).is_err());
    }
}