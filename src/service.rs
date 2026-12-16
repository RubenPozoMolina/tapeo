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

/// Orchestrates menu management (products and categories) for staff users.
///
/// Every mutation is validated server-side, audited with the acting username
/// and applied through the repository. The service never trusts client input.
pub struct MenuService {
    repository: PostgresRepository,
}

/// Result of deleting a product: whether it was removed or archived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductDeletion {
    /// The product had no orders and was physically removed.
    Deleted,
    /// Orders reference the product, so it was archived instead.
    Archived,
}

impl MenuService {
    pub fn new(repository: PostgresRepository) -> Self {
        Self { repository }
    }

    /// Lists products for the management screen.
    pub fn list_products(&self, query: &crate::model::ProductListQuery) -> AppResult<Vec<crate::model::Product>> {
        self.repository.list_products(query)
    }

    /// Lists every category with its product count.
    pub fn list_categories(&self) -> AppResult<Vec<crate::model::Category>> {
        self.repository.list_categories()
    }

    /// Creates a product after full validation; returns its id.
    pub fn create_product(&self, username: &str, form: &crate::model::ProductForm) -> AppResult<i32> {
        let names = self.repository.active_product_names(None)?;
        let categories = self.repository.list_categories()?;
        validation::validate_product_form(form, &names, &categories)?;

        let id = self.repository.create_product(form)?;
        self.repository.record_audit(username, "product.create", "product", Some(&id.to_string()), form.name.trim());
        info!(product_id = id, username, "product created");
        Ok(id)
    }

    /// Edits a product after full validation.
    pub fn update_product(&self, username: &str, product_id: i32, form: &crate::model::ProductForm) -> AppResult<()> {
        if self.repository.get_product(product_id)?.is_none() {
            return Err(AppError::NotFound("product not found".into()));
        }
        let names = self.repository.active_product_names(Some(product_id))?;
        let categories = self.repository.list_categories()?;
        validation::validate_product_form(form, &names, &categories)?;

        if !self.repository.update_product(product_id, form)? {
            return Err(AppError::NotFound("product not found".into()));
        }
        self.repository.record_audit(username, "product.update", "product", Some(&product_id.to_string()), form.name.trim());
        info!(product_id, username, "product updated");
        Ok(())
    }

    /// Toggles availability of a product (quick action from the list).
    pub fn set_availability(&self, username: &str, product_id: i32, available: bool) -> AppResult<()> {
        if !self.repository.set_product_availability(product_id, available)? {
            return Err(AppError::NotFound("product not found".into()));
        }
        self.repository.record_audit(username, if available { "product.enable" } else { "product.disable" }, "product", Some(&product_id.to_string()), "");
        info!(product_id, available, username, "product availability changed");
        Ok(())
    }

    /// Deletes a product without orders, archiving it when orders exist.
    pub fn remove_product(&self, username: &str, product_id: i32) -> AppResult<ProductDeletion> {
        if self.repository.get_product(product_id)?.is_none() {
            return Err(AppError::NotFound("product not found".into()));
        }
        if self.repository.product_has_orders(product_id)? {
            self.repository.archive_product(product_id)?;
            self.repository.record_audit(username, "product.archive", "product", Some(&product_id.to_string()), "");
            info!(product_id, username, "product archived (referenced by orders)");
            Ok(ProductDeletion::Archived)
        } else {
            self.repository.delete_product(product_id)?;
            self.repository.record_audit(username, "product.delete", "product", Some(&product_id.to_string()), "");
            info!(product_id, username, "product deleted");
            Ok(ProductDeletion::Deleted)
        }
    }

    /// Restores an archived product.
    pub fn restore_product(&self, username: &str, product_id: i32) -> AppResult<()> {
        if !self.repository.restore_product(product_id)? {
            return Err(AppError::NotFound("archived product not found".into()));
        }
        self.repository.record_audit(username, "product.restore", "product", Some(&product_id.to_string()), "");
        info!(product_id, username, "product restored");
        Ok(())
    }

    /// Creates a category after validation.
    pub fn create_category(&self, username: &str, form: &crate::model::CategoryForm) -> AppResult<i32> {
        validation::validate_category_form(form)?;
        self.ensure_category_name_free(form, None)?;
        let id = self.repository.create_category(form)?;
        self.repository.record_audit(username, "category.create", "category", Some(&id.to_string()), form.name.trim());
        info!(category_id = id, username, "category created");
        Ok(id)
    }

    /// Renames / reorders / shows or hides a category.
    pub fn update_category(&self, username: &str, category_id: i32, form: &crate::model::CategoryForm, hidden: Option<bool>) -> AppResult<()> {
        validation::validate_category_form(form)?;
        self.ensure_category_name_free(form, Some(category_id))?;
        if !self.repository.update_category(category_id, form, hidden)? {
            return Err(AppError::NotFound("category not found".into()));
        }
        let action = match hidden {
            Some(true) => "category.hide",
            Some(false) => "category.show",
            None => "category.update",
        };
        self.repository.record_audit(username, action, "category", Some(&category_id.to_string()), form.name.trim());
        info!(category_id, username, "category updated");
        Ok(())
    }

    /// Deletes a category only when empty (repository enforces the rule).
    pub fn delete_category(&self, username: &str, category_id: i32) -> AppResult<()> {
        match self.repository.delete_category(category_id)? {
            true => {
                self.repository.record_audit(username, "category.delete", "category", Some(&category_id.to_string()), "");
                info!(category_id, username, "category deleted");
                Ok(())
            }
            false => Err(AppError::NotFound("category not found".into())),
        }
    }

    /// Rejects category names already used by another category (case-insensitive).
    fn ensure_category_name_free(&self, form: &crate::model::CategoryForm, exclude_id: Option<i32>) -> AppResult<()> {
        let name = form.name.trim().to_lowercase();
        let categories = self.repository.list_categories()?;
        let duplicate = categories.iter().any(|category| {
            category.name.to_lowercase() == name && Some(category.id) != exclude_id
        });
        if duplicate {
            return Err(AppError::Validation(vec![crate::error::ValidationError {
                field: "name".to_string(),
                message: "a category with this name already exists".to_string(),
            }]));
        }
        Ok(())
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