//! Integration tests for Tapeo application.
//!
//! These tests run against a real PostgreSQL database and HTTP server.
//! Run with: cargo test --test integration

mod auth;
mod orders;
mod reports;
mod look_and_feel;

use std::net::TcpListener;
use std::process::{Child, Command};
use std::time::Duration;
use reqwest::blocking::Client;
use tokio_postgres::{NoTls, Client as PgClient};

/// Test server configuration.
pub struct TestConfig {
    pub base_url: String,
    pub db_url: String,
    pub admin_username: String,
    pub admin_password: String,
}

impl Default for TestConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8765".to_string(),
            db_url: std::env::var("TAPEO_TEST_DATABASE_URL")
                .unwrap_or_else(|_| "postgresql://tapeo:tapeo_secret@localhost:5432/tapeo_test".to_string()),
            admin_username: "admin".to_string(),
            admin_password: "testpassword".to_string(),
        }
    }
}

/// Helper to find an available port.
pub fn find_free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Start a test PostgreSQL database.
///
/// This assumes PostgreSQL is running and creates/connects to a test database.
pub async fn setup_test_db(db_url: &str) -> Result<PgClient, Box<dyn std::error::Error>> {
    let (db_name, rest) = db_url.rsplit_once('/').unwrap_or(("test", db_url));
    let setup_url = format!("postgresql{}", rest);
    
    let (client, conn) = tokio_postgres::connect(&setup_url, NoTls)
        .await?;
    
    tokio::spawn(async move {
        if let Err(e) = conn.await {
            eprintln!("Connection error: {}", e);
        }
    });
    
    // Drop existing database if exists
    let _ = client.batch_execute(&format!("DROP DATABASE IF EXISTS {}", db_name)).await;
    
    // Create test database
    client.batch_execute(&format!("CREATE DATABASE {}", db_name)).await?;
    
    // Connect to test database
    let test_db_url = format!("{}/{}", rest, db_name);
    let (client, conn) = tokio_postgres::connect(&test_db_url, NoTls).await?;
    
    tokio::spawn(async move {
        if let Err(e) = conn.await {
            eprintln!("Connection error: {}", e);
        }
    });
    
    Ok(client)
}

/// Run database migrations.
pub async fn run_migrations(client: &PgClient, migrations_path: &str, admin_username: &str, admin_hash: &str) -> Result<(), Box<dyn std::error::Error>> {
    // This is a simplified migration runner for tests
    // In production, use the actual migration module
    
    // Create migrations table
    client.batch_execute(
        "CREATE TABLE IF NOT EXISTS _migrations (
            version BIGINT PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"
    ).await?;
    
    // Run schema migration (read from file)
    let schema_sql = std::fs::read_to_string(format!("{}/migrations/001_init.sql", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_default();
    
    if !schema_sql.is_empty() {
        client.batch_execute(&schema_sql).await?;
        client.execute(
            "INSERT INTO _migrations (version, name) VALUES (1, '001_init.sql')",
            &[]
        ).await?;
    }
    
    // Create admin user
    client.execute(
        "INSERT INTO users (username, password_hash) VALUES ($1, $2)",
        &[&admin_username, &admin_hash]
    ).await?;
    
    // Seed menu
    let menu_sql = std::fs::read_to_string(format!("{}/migrations/003_seed_menu.sql", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_default();
    
    if !menu_sql.is_empty() {
        client.execute("BEGIN", &[]).await?;
        for statement in menu_sql.split(';').filter(|s| !s.trim().is_empty()) {
            let _ = client.batch_execute(statement).await;
        }
        client.execute("COMMIT", &[]).await?;
    }
    
    Ok(())
}

/// HTTP client wrapper for tests.
pub struct TestClient {
    client: Client,
    config: TestConfig,
    cookie_store: reqwest::cookie::Jar,
}

impl TestClient {
    pub fn new(config: TestConfig) -> Self {
        let jar = reqwest::cookie::Jar::default();
        let client = Client::builder()
            .cookie_provider(std::sync::Arc::new(jar.clone()))
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap();
        
        Self {
            client,
            config,
            cookie_store: jar,
        }
    }
    
    pub fn base_url(&self) -> &str {
        &self.config.base_url
    }
    
    pub fn login(&self, username: &str, password: &str) -> Result<(), Box<dyn std::error::Error>> {
        let _ = self.client.post(&format!("{}/admin/login", self.config.base_url))
            .form(&[("username", username), ("password", password)])
            .send()?;
        Ok(())
    }
    
    pub fn logout(&self) -> Result<(), Box<dyn std::error::Error>> {
        let _ = self.client.get(&format!("{}/admin/logout", self.config.base_url))
            .send()?;
        Ok(())
    }
    
    pub fn get(&self, path: &str) -> reqwest::blocking::Response {
        self.client.get(&format!("{}{}", self.config.base_url, path))
            .send()
            .unwrap()
    }
    
    pub fn post(&self, path: &str, body: &str) -> reqwest::blocking::Response {
        self.client.post(&format!("{}{}", self.config.base_url, path))
            .body(body.to_string())
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send()
            .unwrap()
    }
}

/// Setup test environment.
pub fn setup() -> (TestConfig, PgClient) {
    let config = TestConfig::default();
    
    let rt = tokio::runtime::Runtime::new().unwrap();
    let client = rt.block_on(setup_test_db(&config.db_url)).unwrap();
    
    // Hash password
    let password_hash = argon2::hash_encoded(
        config.admin_password.as_bytes(),
        &argon2::salt(&config.admin_password),
        &argon2::Config::default(),
    ).unwrap();
    
    // Run migrations
    rt.block_on(run_migrations(&client, "./migrations", &config.admin_username, &password_hash)).unwrap();
    
    (config, client)
}
