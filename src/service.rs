//! Business logic between HTTP handlers and the repository.
//!
//! Services are small, synchronous objects. They enforce business rules
//! (validation, order numbering, report ranges) and translate repository
//! results into the shapes the web layer needs.

use std::collections::HashMap;

use tracing::{info, warn};

use crate::error::{AppError, AppResult};
use crate::model::{CostReport, OrderSubmission};
use crate::repository::PostgresRepository;
use crate::validation;

/// Generates a human-friendly order number such as `T-7K3QM9`.
///
/// Format: `T-` followed by 6 uppercase alphanumeric characters drawn from a
/// cryptographically random source.
pub fn generate_order_number() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 6];
    use rand::RngCore;
    rand::thread_rng().fill_bytes(&mut bytes);
    let suffix: String = bytes
        .iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect();
    format!("T-{}", suffix)
}

/// Orchestrates order creation: validation, numbering, persistence.
pub struct OrderService {
    repository: PostgresRepository,
}

impl OrderService {
    pub fn new(repository: PostgresRepository) -> Self {
        Self { repository }
    }

    /// Validates and stores a customer order, returning its order number.
    pub fn place_order(&self, submission: &OrderSubmission) -> AppResult<String> {
        let available = self.available_product_map()?;
        validation::validate_order(submission, &available)?;

        let lines: Vec<(i32, i32)> = submission
            .items
            .iter()
            .map(|item| (item.product_id, item.quantity))
            .collect();

        // Retry on the (astronomically unlikely) order-number collision.
        for _ in 0..3 {
            let order_number = generate_order_number();
            match self.repository.create_order(
                &order_number,
                submission.customer_name.trim(),
                submission.customer_phone.trim(),
                &submission.pickup_time,
                submission.notes.trim(),
                &lines,
            ) {
                Ok(number) => {
                    info!(order_number = %number, "order placed");
                    return Ok(number);
                }
                Err(AppError::Internal(_)) => {
                    warn!("order insert failed, retrying with a new number");
                    continue;
                }
                Err(error) => return Err(error),
            }
        }
        Err(AppError::Internal("could not allocate a unique order number".into()))
    }

    /// Maps every product id to its availability flag (for validation).
    fn available_product_map(&self) -> AppResult<HashMap<i32, bool>> {
        let menu = self.repository.menu()?;
        Ok(menu
            .iter()
            .flat_map(|group| group.products.iter())
            .map(|product| (product.id, product.available))
            .collect())
    }

    /// Returns the full menu grouped by category (used by the menu endpoint).
    pub fn menu(&self) -> AppResult<Vec<crate::model::CategoryWithProducts>> {
        self.repository.menu()
    }

    /// Returns the featured products shown on the home page.
    pub fn featured_products(&self, limit: i64) -> AppResult<Vec<crate::model::Product>> {
        self.repository.featured_products(limit)
    }

    /// Returns the confirmed order for the confirmation page.
    pub fn confirmed_order(&self, order_number: &str) -> AppResult<Option<crate::model::ConfirmedOrder>> {
        self.repository.order_by_number(order_number)
    }
}

/// Orchestrates the staff reporting area.
pub struct ReportService {
    repository: PostgresRepository,
}

impl ReportService {
    pub fn new(repository: PostgresRepository) -> Self {
        Self { repository }
    }

    /// Builds the cost report for an inclusive date range, validating it.
    pub fn cost_report(&self, from: &str, to: &str) -> AppResult<CostReport> {
        let report = self.repository.cost_report(from, to)?;
        info!(from, to, days = report.by_day.len(), "cost report generated");
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_numbers_have_expected_shape() {
        let number = generate_order_number();
        assert!(number.starts_with("T-"));
        assert_eq!(number.len(), 8);
        assert!(number[2..].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    }

    #[test]
    fn order_numbers_are_unique_enough() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..1000 {
            assert!(seen.insert(generate_order_number()));
        }
    }
}