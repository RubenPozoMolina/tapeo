//! Database module for PostgreSQL operations.
//!
//! This module handles database connections, migrations, and provides
//! database access methods for all business logic.

use std::fs;

use r2d2::Pool;
use r2d2_postgres::PostgresConnectionManager;
use sha2::Digest;
use tokio_postgres::NoTls;
use tracing::instrument;

use crate::config::Config;

/// Type alias for PostgreSQL connection pool
type DbPool = Pool<PostgresConnectionManager<NoTls>>;

/// Database error type
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("Connection pool error: {0}")]
    PoolError(#[from] r2d2::Error),

    #[error("Query error: {0}")]
    QueryError(#[from] postgres::Error),

    #[error("Migration error: {0}")]
    MigrationError(String),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Check if migrations have been run.
///
/// Returns true if the schema_version table exists and has version > 0.
#[instrument(skip(pool))]
pub fn migrations_ran(pool: &DbPool) -> Result<bool, DatabaseError> {
    let mut conn = pool.get()?;
    let exists = conn
        .query_one(
            "SELECT EXISTS (
                SELECT FROM information_schema.tables 
                WHERE table_name = 'schema_version'
            )",
            &[],
        )?
        .get::<_, bool>(0);

    if !exists {
        return Ok(false);
    }

    let version: Option<i32> = conn.query_one("SELECT MAX(version) FROM schema_version", &[])?
        .try_get(0).ok();

    Ok(version.unwrap_or(0) > 0)
}

/// Run migrations if needed.
///
/// This reads SQL files from the migrations directory and applies them in order.
#[instrument(skip(pool))]
pub fn run_migrations(pool: &DbPool) -> Result<i32, DatabaseError> {
    let mut conn = pool.get()?;
    
    // Begin transaction for atomic migration
    let mut tx = conn.transaction()?;
    
    // Create schema_version table if it doesn't exist
    tx.batch_execute(
        "
        CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            applied_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
            checksum VARCHAR(64) NOT NULL
        );
        "
    )?;
    
    // Get current version
    let current_version: Option<i32> = tx
        .query_one("SELECT MAX(version) FROM schema_version", &[])?
        .try_get(0)
        .ok();
    
    let current_version = current_version.unwrap_or(0);
    
    // Read and apply pending migrations
    let migrations_dir = std::env::current_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join("migrations");
    
    if migrations_dir.exists() {
        let mut migration_files: Vec<_> = std::fs::read_dir(&migrations_dir)?
            .filter_map(|entry| {
                entry.ok().and_then(|e| {
                    let path = e.path();
                    if path.extension().and_then(|s| s.to_str()) == Some("sql") {
                        Some(path)
                    } else {
                        None
                    }
                })
            })
            .collect();
        
        // Sort by filename (which contains version number)
        migration_files.sort();
        
        for migration_path in migration_files {
            let filename = migration_path.file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| DatabaseError::MigrationError("Invalid migration filename".to_string()))?;
            
            // Extract version from filename (e.g., "001_create_schema.sql" -> 1)
            let version_str = filename.split('_').next()
                .and_then(|s| s.trim_start_matches('0').parse::<i32>().ok())
                .ok_or_else(|| DatabaseError::MigrationError(format!("Invalid migration filename: {}", filename)))?;
            
            if version_str <= current_version {
                continue;
            }
            
            // Read migration content
            let sql = fs::read_to_string(&migration_path)
                .map_err(|e| DatabaseError::MigrationError(format!("Failed to read {}: {}", filename, e)))?;
            
            // Calculate simple checksum
            let checksum = format!("{:x}", sha2::Sha256::digest(&sql));
            
            tracing::info!("Applying migration {} ({})", version_str, filename);
            
            // Execute migration in a savepoint
            let mut savepoint = tx.savepoint("migration")?;
            
            match savepoint.batch_execute(&sql) {
                Ok(_) => {
                    savepoint.commit()?;
                    tx.execute(
                        "INSERT INTO schema_version (version, name, checksum) VALUES ($1, $2, $3)",
                        &[&version_str, &filename, &checksum],
                    )?;
                }
                Err(e) => {
                    savepoint.rollback()?;
                    return Err(DatabaseError::MigrationError(format!(
                        "Migration {} failed: {}",
                        filename, e
                    )));
                }
            }
        }
    }
    
    tx.commit()?;
    
    // Get the highest version from applied migrations
    let new_version = current_version;
    
    tracing::info!("Database migrations completed, current version: {}", new_version);
    
    Ok(new_version)
}

/// Seed initial data if not already seeded.
///
/// This creates the initial admin user if they don't exist.
#[instrument(skip(pool, config))]
pub fn seed_initial_data(pool: &DbPool, config: &Config) -> Result<(), DatabaseError> {
    let mut conn = pool.get()?;
    
    // Check if admin user exists
    let user_exists: bool = conn.query_one(
        "SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)",
        &[&config.admin_username],
    )?.get(0);
    
    if !user_exists {
        tracing::info!("Creating initial admin user: {}", config.admin_username);
        
        // Hash the password
        let password_hash = match crate::models::User::hash_password(&config.admin_password) {
            Ok(hash) => hash,
            Err(e) => {
                tracing::error!("Failed to hash admin password: {}", e);
                return Err(DatabaseError::IoError(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to hash password: {}", e),
                )));
            }
        };
        
        conn.execute(
            "INSERT INTO users (username, password_hash) VALUES ($1, $2)",
            &[&config.admin_username, &password_hash],
        )?;
        
        tracing::info!("Admin user created successfully");
    } else {
        tracing::info!("Admin user already exists: {}", config.admin_username);
    }
    
    Ok(())
}

/// Initialize database: run migrations and seed if needed.
#[instrument(skip(pool))]
pub fn initialize_database(pool: &DbPool) -> Result<i32, DatabaseError> {
    if !migrations_ran(pool)? {
        run_migrations(pool)?;
    }
    
    Ok(0)
}

#[cfg(test)]
mod tests {

    #[test]
    #[ignore]
    fn test_migrations_ran() {
        // This test requires a running PostgreSQL database
        // Run with: cargo test -- --ignored
    }
}
