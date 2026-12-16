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

/// Validates a product create/edit form, collecting **all** field errors.
///
/// `existing_names` contains the names of every non-archived product except
/// the one being edited (lower-cased), used for the uniqueness rule.
pub fn validate_product_form(
    form: &crate::model::ProductForm,
    existing_names: &std::collections::HashSet<String>,
    categories: &[crate::model::Category],
) -> Result<(), AppError> {
    let mut errors: Vec<ValidationError> = Vec::new();

    let name = form.name.trim();
    if name.is_empty() {
        errors.push(field_error("name", "name is required"));
    } else if name.chars().count() > 200 {
        errors.push(field_error("name", "name must be at most 200 characters"));
    } else if existing_names.contains(&name.to_lowercase()) {
        errors.push(field_error("name", "a product with this name already exists"));
    }

    match form.category_id.trim().parse::<i32>() {
        Ok(id) if id > 0 && categories.iter().any(|category| category.id == id) => {}
        _ => errors.push(field_error("category_id", "choose an existing category")),
    }

    match parse_money(&form.unit_cost) {
        Some(_) => {}
        None => errors.push(field_error("unit_cost", "enter a non-negative amount with at most two decimals")),
    }
    match parse_money(&form.sale_price) {
        Some(price) if price > rust_decimal::Decimal::ZERO => {}
        Some(_) => errors.push(field_error("sale_price", "sale price must be greater than zero")),
        None => errors.push(field_error("sale_price", "enter a non-negative amount with at most two decimals")),
    }

    if form.display_order.trim().parse::<i32>().is_err() {
        errors.push(field_error("display_order", "display order must be an integer"));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Validates a category create/rename form, collecting all field errors.
pub fn validate_category_form(form: &crate::model::CategoryForm) -> Result<(), AppError> {
    let mut errors: Vec<ValidationError> = Vec::new();

    let name = form.name.trim();
    if name.is_empty() {
        errors.push(field_error("name", "category name is required"));
    } else if name.chars().count() > 100 {
        errors.push(field_error("name", "name must be at most 100 characters"));
    }

    if form.display_order.trim().parse::<i32>().is_err() {
        errors.push(field_error("display_order", "display order must be an integer"));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Parses a non-negative decimal amount with at most two decimal places.
///
/// Accepts plain digits and one optional decimal point; rejects empty,
/// negative, non-numeric and more-than-two-decimal inputs.
pub fn parse_money(value: &str) -> Option<rust_decimal::Decimal> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Reject anything that is not digits and at most one dot.
    if !trimmed.chars().all(|c| c.is_ascii_digit() || c == '.') || trimmed.matches('.').count() > 1 {
        return None;
    }
    let decimal = rust_decimal::Decimal::from_str_exact(trimmed).ok()?;
    if decimal.is_sign_negative() {
        return None;
    }
    // Enforce the two-decimal-place storage precision.
    let scaled = decimal.round_dp(2);
    if scaled != decimal {
        return None;
    }
    Some(decimal)
}

/// Checks that a category id refers to an existing category.
pub fn validate_category_exists(
    form: &crate::model::ProductForm,
    categories: &[crate::model::Category],
) -> Result<(), AppError> {
    let category_id = match form.category_id.trim().parse::<i32>() {
        Ok(id) => id,
        Err(_) => return Ok(()), // reported by validate_product_form
    };
    if categories.iter().any(|category| category.id == category_id) {
        Ok(())
    } else {
        Err(AppError::Validation(vec![field_error(
            "category_id",
            "unknown category",
        )]))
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

    // ------------------------------------------------------ money parsing

    #[test]
    fn parse_money_accepts_valid_amounts() {
        for value in ["0", "1", "1.5", "1.50", "12.34", "999999.99"] {
            assert!(parse_money(value).is_some(), "{} should parse", value);
        }
    }

    #[test]
    fn parse_money_rejects_invalid_amounts() {
        for value in ["", "  ", "-1", "1.234", "abc", "1,5", "1.2.3", "1e5", "+1"] {
            assert!(parse_money(value).is_none(), "{} should not parse", value);
        }
    }

    // ------------------------------------------------------ product form

    fn valid_product_form() -> crate::model::ProductForm {
        crate::model::ProductForm {
            name: "Croquetas".into(),
            description: String::new(),
            category_id: "1".into(),
            unit_cost: "1.20".into(),
            sale_price: "4.50".into(),
            available: true,
            display_order: "1".into(),
        }
    }

    fn existing_names(names: &[&str]) -> std::collections::HashSet<String> {
        names.iter().map(|name| name.to_lowercase()).collect()
    }

    fn categories_fixture() -> Vec<crate::model::Category> {
        vec![crate::model::Category {
            id: 1,
            name: "Starters".into(),
            description: String::new(),
            display_order: 1,
            hidden: false,
            product_count: 0,
        }]
    }

    fn field_errors_of(error: &AppError) -> Vec<(String, String)> {
        match error {
            AppError::Validation(errors) => errors
                .iter()
                .map(|e| (e.field.clone(), e.message.clone()))
                .collect(),
            other => panic!("expected validation error, got {}", other),
        }
    }

    #[test]
    fn product_form_accepts_valid_input() {
        assert!(validate_product_form(&valid_product_form(), &existing_names(&[]), &categories_fixture()).is_ok());
    }

    #[test]
    fn product_form_requires_name_and_money() {
        let mut form = valid_product_form();
        form.name = "  ".into();
        form.unit_cost = "-1".into();
        form.sale_price = "abc".into();
        let error = validate_product_form(&form, &existing_names(&[]), &categories_fixture()).expect_err("must fail");
        let fields = field_errors_of(&error);
        let names: Vec<&str> = fields.iter().map(|(field, _)| field.as_str()).collect();
        assert!(names.contains(&"name"));
        assert!(names.contains(&"unit_cost"));
        assert!(names.contains(&"sale_price"));
    }

    #[test]
    fn product_form_rejects_duplicate_names_case_insensitively() {
        let mut form = valid_product_form();
        form.name = "CROQUETAS".into();
        let error = validate_product_form(&form, &existing_names(&["croquetas"]), &categories_fixture()).expect_err("must fail");
        assert!(field_errors_of(&error).iter().any(|(field, _)| field == "name"));
    }

    #[test]
    fn product_form_rejects_bad_category_and_order() {
        let mut form = valid_product_form();
        form.category_id = "abc".into();
        form.display_order = "first".into();
        let error = validate_product_form(&form, &existing_names(&[]), &categories_fixture()).expect_err("must fail");
        let names = field_errors_of(&error);
        assert!(names.iter().any(|(field, _)| field == "category_id"));
        assert!(names.iter().any(|(field, _)| field == "display_order"));
    }

    #[test]
    fn category_form_validation() {
        let mut form = crate::model::CategoryForm {
            name: "Tapas".into(),
            description: String::new(),
            display_order: "1".into(),
        };
        assert!(validate_category_form(&form).is_ok());

        form.name = String::new();
        form.display_order = "x".into();
        let error = validate_category_form(&form).expect_err("must fail");
        let names = field_errors_of(&error);
        assert!(names.iter().any(|(field, _)| field == "name"));
        assert!(names.iter().any(|(field, _)| field == "display_order"));
    }
}