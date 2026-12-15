//! Versioned SQL migrations applied at startup.
//!
//! Migration files live in a directory (default `migrations/`), named with a
//! numeric prefix (`001_create_schema.sql`). The runner applies every file not
//! yet recorded in `schema_migrations`, each inside a transaction.
//!
//! Two placeholders may appear inside migration files and are substituted by
//! the runner before execution (never stored in the repository):
//! `{{ADMIN_USERNAME}}` and `{{ADMIN_PASSWORD_HASH}}`.

use std::fs;
use std::path::{Path, PathBuf};

use tokio_postgres::NoTls;
use tracing::{error, info};

use crate::error::{AppError, AppResult};

/// One discovered migration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    /// Monotonic version taken from the numeric filename prefix.
    pub version: i64,
    /// File name (for logging and the database record).
    pub name: String,
    /// Absolute path to the file.
    pub path: PathBuf,
}

/// Applies pending migrations found in a directory.
pub struct MigrationRunner;

impl MigrationRunner {
    /// Runs all pending migrations against `database_url`.
    ///
    /// The initial administrator credentials are supplied as an already
    /// Argon2-hashed password so the hash never travels through SQL files.
    pub async fn run_all(
        database_url: &str,
        migrations_path: &str,
        admin_username: &str,
        admin_password_hash: &str,
    ) -> AppResult<usize> {
        let (mut client, connection) = tokio_postgres::connect(database_url, NoTls).await.map_err(|e| {
            AppError::Internal(format!("cannot connect to database: {}", e))
        })?;
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                error!("database connection error: {}", error);
            }
        });

        let applied = Self::apply_pending(&mut client, migrations_path, admin_username, admin_password_hash).await?;
        Ok(applied)
    }

    /// Applies every migration file not yet recorded, each in its own transaction.
    async fn apply_pending(
        client: &mut tokio_postgres::Client,
        migrations_path: &str,
        admin_username: &str,
        admin_password_hash: &str,
    ) -> AppResult<usize> {
        client
            .batch_execute(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                     version BIGINT PRIMARY KEY,
                     name TEXT NOT NULL,
                     applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 )",
            )
            .await?;

        let migrations = discover_migrations(migrations_path)?;
        let mut applied_count = 0;

        for migration in migrations {
            if Self::is_applied(client, migration.version).await? {
                continue;
            }
            let sql = render_migration(&migration, admin_username, admin_password_hash)?;
            Self::apply_one(client, &sql, &migration).await?;
            applied_count += 1;
        }

        Ok(applied_count)
    }

    async fn is_applied(client: &mut tokio_postgres::Client, version: i64) -> AppResult<bool> {
        let row = client
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM schema_migrations WHERE version = $1)",
                &[&version],
            )
            .await?;
        Ok(row.get(0))
    }

    async fn apply_one(
        client: &mut tokio_postgres::Client,
        sql: &str,
        migration: &Migration,
    ) -> AppResult<()> {
        let transaction = client.transaction().await.map_err(AppError::from)?;
        transaction.batch_execute(sql).await.map_err(|e| {
            AppError::Internal(format!("migration {} failed: {}", migration.name, e))
        })?;
        transaction
            .execute(
                "INSERT INTO schema_migrations (version, name) VALUES ($1, $2)",
                &[&migration.version, &migration.name],
            )
            .await?;
        transaction.commit().await?;
        info!(version = migration.version, name = %migration.name, "migration applied");
        Ok(())
    }
}

/// Lists migration files sorted by their numeric prefix.
pub fn discover_migrations(migrations_path: &str) -> AppResult<Vec<Migration>> {
    let directory = Path::new(migrations_path);
    if !directory.is_dir() {
        return Err(AppError::Internal(format!(
            "migrations directory not found: {}",
            directory.display()
        )));
    }

    let mut migrations: Vec<Migration> = Vec::new();
    let entries = fs::read_dir(directory).map_err(|e| {
        AppError::Internal(format!("cannot read migrations directory: {}", e))
    })?;

    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if !name.ends_with(".sql") {
            continue;
        }
        let version = name
            .split('_')
            .next()
            .and_then(|prefix| prefix.parse::<i64>().ok())
            .ok_or_else(|| {
                AppError::Internal(format!(
                    "migration file '{}' must start with a numeric prefix (e.g. 001_name.sql)",
                    name
                ))
            })?;
        migrations.push(Migration {
            version,
            name,
            path,
        });
    }

    migrations.sort_by_key(|migration| migration.version);
    if migrations.is_empty() {
        return Err(AppError::Internal(format!(
            "no migration files found in {}",
            directory.display()
        )));
    }
    Ok(migrations)
}

/// Reads a migration file and substitutes the runtime placeholders.
fn render_migration(
    migration: &Migration,
    admin_username: &str,
    admin_password_hash: &str,
) -> AppResult<String> {
    let sql = fs::read_to_string(&migration.path).map_err(|e| {
        AppError::Internal(format!("cannot read migration {}: {}", migration.name, e))
    })?;
    Ok(sql
        .replace("{{ADMIN_USERNAME}}", admin_username)
        .replace("{{ADMIN_PASSWORD_HASH}}", admin_password_hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_and_sorts_migration_files() {
        let dir = std::env::temp_dir().join(format!("tapeo-mig-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("002_b.sql"), "SELECT 1").unwrap();
        fs::write(dir.join("001_a.sql"), "SELECT 1").unwrap();
        fs::write(dir.join("notes.txt"), "ignore me").unwrap();

        let migrations = discover_migrations(dir.to_str().unwrap()).unwrap();
        assert_eq!(migrations.len(), 2);
        assert_eq!(migrations[0].version, 1);
        assert_eq!(migrations[1].version, 2);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_directory_without_migrations() {
        assert!(discover_migrations("/nonexistent/path").is_err());
    }
}