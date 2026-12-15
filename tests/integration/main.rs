//! Integration tests for the Tapeo application.
//!
//! These tests run against a real PostgreSQL database and verify the
//! complete request/response cycle of the application.

use std::env;

use reqwest::Client;
use tokio_postgres::{Client as PgClient, NoTls};

const TEST_DB_URL: &str = "postgresql://postgres:postgres@localhost:5432/tapeo_test?sslmode=disable";

/// Test configuration  
#[allow(dead_code)]
pub struct TestConfig {
    pub base_url: String,
}

impl Default for TestConfig {
    fn default() -> Self {
        Self {
            base_url: env::var("TAPEO_BASE_URL").unwrap_or_else(|_| "http://localhost:3000".to_string()),
        }
    }
}

/// Setup a test database connection.
pub async fn setup_test_db() -> Result<PgClient, Box<dyn std::error::Error>> {
    let database_url = std::env::var("TAPEO_TEST_DB_URL")
        .unwrap_or_else(|_| TEST_DB_URL.to_string());

    // Parse database URL to get database name
    let db_name = database_url
        .rsplit('/')
        .next()
        .unwrap_or("tapeo_test");

    // Connect to postgres to create/drop test database
    let (postgres_client, _connection) = tokio_postgres::connect(
        "postgresql://postgres:postgres@localhost:5432/postgres?sslmode=disable",
        NoTls,
    ).await?;

    tokio::spawn(async move {
        let _ = _connection.await;
    });

    // Drop existing test database if exists
    let _ = postgres_client.execute(
        &format!("DROP DATABASE IF EXISTS {}", db_name),
        &[],
    ).await;

    // Create test database
    postgres_client.execute(
        &format!("CREATE DATABASE {}", db_name),
        &[],
    ).await?;

    // Connect to test database
    let (client, _connection) = tokio_postgres::connect(&database_url, NoTls).await?;
    
    tokio::spawn(async move {
        let _ = _connection.await;
    });

    // Run migrations
    run_migrations(&client).await?;

    Ok(client)
}

/// Run database migrations on the test database.
pub async fn run_migrations(client: &PgClient) -> Result<(), Box<dyn std::error::Error>> {
    // Create schema_migrations table
    client.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )",
        &[],
    ).await?;

    // Run schema migration
    let schema_sql = include_str!("../../migrations/001_create_schema.sql");
    client.execute(schema_sql, &[]).await?;
    client.execute("INSERT INTO schema_migrations (version) VALUES (1)", &[]).await?;

    // Run seed migration
    let seed_sql = include_str!("../../migrations/002_seed_menu.sql");
    client.execute(seed_sql, &[]).await?;
    client.execute("INSERT INTO schema_migrations (version) VALUES (2)", &[]).await?;

    Ok(())
}

/// Get the test base URL.
pub fn get_base_url() -> String {
    env::var("TAPEO_BASE_URL").unwrap_or_else(|_| "http://localhost:3000".to_string())
}

// Test modules
#[cfg(test)]
mod test_menu;
#[cfg(test)] 
mod test_order;
#[cfg(test)]
mod test_security;
#[cfg(test)]
mod test_look_and_feel;
