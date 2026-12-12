//! Menu service
//! 
//! Handles menu and product queries.

use deadpool_postgres::Pool;
use crate::app::models::{Category, Product};
use crate::app::error::AppError;
use tracing::{info, Instrument};

/// Service for menu operations
pub struct MenuService {
    pool: Pool,
}

impl MenuService {
    /// Create a new menu service
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    /// Get all active categories ordered by sort_order
    pub async fn get_categories(&self) -> Result<Vec<Category>, AppError> {
        info!("Fetching all active categories");
        
        let pool = self.pool.clone();
        let runtime = tokio::runtime::Handle::current();
        
        let categories = runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;
            
            let query_span = tracing::info_span!("db_category_query");
            
            let rows = client
                .query(
                    "
                    SELECT id, name, description, sort_order, active, created_at
                    FROM categories
                    WHERE active = TRUE
                    ORDER BY sort_order ASC, name ASC
                    ",
                    &[],
                )
                .instrument(query_span)
                .await
                .map_err(|e| {
                    tracing::error!("Failed to fetch categories: {}", e);
                    AppError::Database(e.to_string())
                })?;

            let categories = rows
                .into_iter()
                .map(|row| {
                    Category {
                        id: row.get("id"),
                        name: row.get("name"),
                        description: row.get("description"),
                        sort_order: row.get("sort_order"),
                        active: row.get("active"),
                        created_at: row.get("created_at"),
                    }
                })
                .collect();

            Ok::<Vec<Category>, AppError>(categories)
        })?;

        Ok(categories)
    }

    /// Get all active products ordered by category and sort_order
    pub async fn get_products(&self) -> Result<Vec<Product>, AppError> {
        info!("Fetching all active products");
        
        let pool = self.pool.clone();
        let runtime = tokio::runtime::Handle::current();
        
        let products = runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;
            
            let query_span = tracing::info_span!("db_product_query");
            
            let rows = client
                .query(
                    "
                    SELECT p.id, p.category_id, c.name as category_name, 
                           p.name, p.description, p.price, p.cost, 
                           p.available, p.sort_order, p.created_at
                    FROM products p
                    INNER JOIN categories c ON p.category_id = c.id
                    WHERE p.available = TRUE
                      AND c.active = TRUE
                    ORDER BY c.sort_order, p.sort_order, p.name
                    ",
                    &[],
                )
                .instrument(query_span)
                .await
                .map_err(|e| {
                    tracing::error!("Failed to fetch products: {}", e);
                    AppError::Database(e.to_string())
                })?;

            let products = rows
                .into_iter()
                .map(|row| {
                    Product {
                        id: row.get("id"),
                        category_id: row.get("category_id"),
                        category_name: row.get("category_name"),
                        name: row.get("name"),
                        description: row.get("description"),
                        price: row.get("price"),
                        cost: row.get("cost"),
                        available: row.get("available"),
                        sort_order: row.get("sort_order"),
                        created_at: row.get("created_at"),
                    }
                })
                .collect();

            Ok::<Vec<Product>, AppError>(products)
        })?;

        Ok(products)
    }

    /// Get products by category ID
    pub async fn get_products_by_category(&self, category_id: &str) -> Result<Vec<Product>, AppError> {
        let id: uuid::Uuid = category_id.parse()
            .map_err(|_| AppError::InvalidParameter("category_id".to_string()))?;
        
        let pool = self.pool.clone();
        let runtime = tokio::runtime::Handle::current();
        
        let products = runtime.block_on(async {
            let client = pool.get().await
                .map_err(|e| AppError::Database(e.to_string()))?;
            
            let query_span = tracing::info_span!("db_product_category_query", ?category_id);
            
            let rows = client
                .query(
                    "
                    SELECT p.id, p.category_id, c.name as category_name, 
                           p.name, p.description, p.price, p.cost, 
                           p.available, p.sort_order, p.created_at
                    FROM products p
                    INNER JOIN categories c ON p.category_id = c.id
                    WHERE p.available = TRUE
                      AND p.category_id = $1
                    ORDER BY p.sort_order, p.name
                    ",
                    &[&id],
                )
                .instrument(query_span)
                .await
                .map_err(|e| {
                    tracing::error!("Failed to fetch products for category {}: {}", category_id, e);
                    AppError::Database(e.to_string())
                })?;

            let products = rows
                .into_iter()
                .map(|row| {
                    Product {
                        id: row.get("id"),
                        category_id: row.get("category_id"),
                        category_name: row.get("category_name"),
                        name: row.get("name"),
                        description: row.get("description"),
                        price: row.get("price"),
                        cost: row.get("cost"),
                        available: row.get("available"),
                        sort_order: row.get("sort_order"),
                        created_at: row.get("created_at"),
                    }
                })
                .collect();

            Ok::<Vec<Product>, AppError>(products)
        })?;

        Ok(products)
    }

    /// Get categories with their products (grouped by category)
    pub async fn get_menu(&self) -> Result<Vec<(Category, Vec<Product>)>, AppError> {
        let categories = self.get_categories().await?;
        let mut result = Vec::new();

        for category in categories {
            let products = self.get_products_by_category(&category.id.to_string()).await?;
            result.push((category, products));
        }

        Ok(result)
    }
}
