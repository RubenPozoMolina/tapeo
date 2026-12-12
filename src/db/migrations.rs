//! Database migrations
//! 
//! Runs SQL migration files in order on database startup.

use std::fs;
use std::path::Path;
use tokio_postgres::GenericClient;

/// Run all pending migrations
pub async fn run_migrations<C>(client: &mut C, migrations_dir: &Path) -> Result<u32, MigrationError> 
where
    C: GenericClient,
{
    // Ensure migrations table exists
    client.execute(
        r#"
        CREATE TABLE IF NOT EXISTS _migrations (
            version INTEGER PRIMARY KEY,
            name VARCHAR(100) NOT NULL,
            applied_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
        )
        "#,
        &[],
    )
    .await
    .map_err(|e| MigrationError::SetupFailed(e.to_string()))?;

    // Get already applied migrations
    let applied: Vec<i32> = client
        .query("SELECT version FROM _migrations ORDER BY version ASC", &[])
        .await
        .map_err(|e| MigrationError::QueryFailed(e.to_string()))?
        .into_iter()
        .map(|row| row.get("version"))
        .collect();

    let mut applied_count = 0u32;

    // Read and execute migration files
    let mut entries: Vec<_> = fs::read_dir(migrations_dir)
        .map_err(|e| MigrationError::ReadDir(e.to_string()))?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            
            // Check if it's a .sql file
            if path.extension().map(|ext| ext != "sql").unwrap_or(true) {
                return None;
            }
            
            let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let version = file_stem
                .split('_')
                .next()
                .and_then(|v| v.parse::<i32>().ok());
            let name = file_stem.to_string();
            version.map(|v| (v, path, name))
        })
        .collect();

    entries.sort_by_key(|(version, _, _)| *version);

    for (version, path, name) in entries {
        // Check if already applied
        if applied.contains(&version) {
            tracing::debug!("Migration {} already applied, skipping", name);
            continue;
        }

        // Read migration file
        let sql = fs::read_to_string(&path)
            .map_err(|e| MigrationError::ReadFile(path.display().to_string(), e.to_string()))?;

        // Execute migration SQL (skip the INSERT INTO migrations line)
        let sql_without_record = sql.lines()
            .filter(|line| !line.trim().starts_with("INSERT INTO migrations"))
            .collect::<Vec<_>>()
            .join("\n");

        let tx = client.transaction().await
            .map_err(|e| MigrationError::BeginTx(e.to_string()))?;

        let migration_name = name.clone();
        tx.batch_execute(&sql_without_record)
            .await
            .map_err(|e| {
                tracing::error!("Migration {} failed: {}", migration_name, e);
                MigrationError::ExecuteFailed(migration_name, e.to_string())
            })?;

        // Record the migration
        let record_name = name.clone();
        tx.execute(
            "INSERT INTO _migrations (version, name) VALUES ($1, $2)",
            &[&version, &record_name],
        )
        .await
        .map_err(|e| MigrationError::RecordMigration(record_name, e.to_string()))?;

        tx.commit().await
            .map_err(|e| MigrationError::CommitTx(e.to_string()))?;

        applied_count += 1;
        tracing::info!("Applied migration {} ({})", version, name);
    }

    Ok(applied_count)
}

/// Migration errors
#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error("Failed to setup migrations table: {0}")]
    SetupFailed(String),

    #[error("Failed to query applied migrations: {0}")]
    QueryFailed(String),

    #[error("Failed to read migrations directory: {0}")]
    ReadDir(String),

    #[error("Failed to read migration file {}: {}", .0, .1)]
    ReadFile(String, String),

    #[error("Failed to begin transaction for migration: {0}")]
    BeginTx(String),

    #[error("Migration {} failed: {}", .0, .1)]
    ExecuteFailed(String, String),

    #[error("Failed to record migration {}: {}", .0, .1)]
    RecordMigration(String, String),

    #[error("Failed to commit transaction: {0}")]
    CommitTx(String),
}
