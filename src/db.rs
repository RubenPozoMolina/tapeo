//! Database module - connection pool and migrations

use deadpool_postgres::{Manager, Pool, Runtime};
use tokio_postgres::NoTls;
use tracing::info;

/// Create a new database connection pool.
pub fn create_pool(database_url: &str) -> Pool {
    let db_url_display = format!(
        "{}://***:***@{}",
        database_url.split('@').next().unwrap_or(""),
        database_url.split('@').nth(1).unwrap_or("")
    );
    info!(url = db_url_display, "Database pool created");

    let manager = Manager::new(database_url, NoTls);

    Pool::builder(manager)
        .max_size(10)
        .runtime(Runtime::Tokio1)
        .build()
        .expect("Failed to create database pool")
}

pub use migrations::run_migrations;
pub mod queries;

mod migrations {
    use std::fs;
    use std::path::Path;
    use tokio_postgres::Client;
    use tracing::{info, error};

    /// Run database migrations.
    pub fn run_migrations(
        client: &Client,
        migrations_path: &str,
        admin_username: &str,
        admin_password_hash: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        info!(path = migrations_path, "Running database migrations");

        // Create migrations tracking table
        client.batch_execute(
            "CREATE TABLE IF NOT EXISTS _migrations (
                version BIGINT PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
        )?;

        // Get list of applied migrations
        let mut applied = Vec::new();
        for row in client.query("SELECT version FROM _migrations ORDER BY version", &[])? {
            let version: i64 = row.get(0);
            applied.push(version);
        }

        // Find migration files
        let migrations_dir = Path::new(migrations_path);
        if !migrations_dir.exists() {
            return Err(format!("Migrations directory not found: {}", migrations_path).into());
        }

        let mut files: Vec<(i64, String, String)> = Vec::new();
        for entry in fs::read_dir(migrations_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("sql") {
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    if let Some((version, rest)) = name.split_once('_') {
                        files.push((
                            version.trim_start_matches('0').parse()?,
                            rest.trim_end_matches(".sql").to_string(),
                            path.to_string_lossy().to_string(),
                        ));
                    }
                }
            }
        }

        files.sort_by_key(|f| f.0);

        // Apply pending migrations
        let mut applied_count = 0;
        for (version, name, path) in files {
            if applied.contains(&version) {
                info!(version, name, "Migration already applied");
                continue;
            }

            info!(version, name, "Applying migration");
            let sql = fs::read_to_string(&path)?;

            // Replace placeholders (for admin seeding)
            let exec_sql = sql
                .replace("{{admin_username}}", admin_username)
                .replace("{{admin_password_hash}}", admin_password_hash);

            client.batch_execute(&exec_sql)?;
            client.execute(
                "INSERT INTO _migrations (version, name) VALUES ($1, $2)",
                &[&version, &name],
            )?;
            applied_count += 1;
            info!(version, name, "Migration applied successfully");
        }

        info!(applied = applied_count, "Migrations complete");
        Ok(())
    }
}
