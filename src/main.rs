//! Tapeo - Web application for a take-away food company
//! 
//! Main entry point that initializes configuration, database, and starts the server.

mod app;
mod config;
mod db;
mod http;
mod security;
mod database;
mod utils;

#[cfg(test)]
mod tests;

use tracing::info;
use std::str::FromStr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration
    let config = config::Config::load()
        .map_err(|e| {
            eprintln!("Failed to load configuration: {}", e);
            e
        })?;

    // Parse log level
    let log_level = tracing::level_filters::LevelFilter::from_str(&config.log_level)
        .unwrap_or(tracing::level_filters::LevelFilter::INFO);

    // Initialize logging
    tracing_subscriber::fmt()
        .with_max_level(log_level)
        .json()
        .init();

    info!(
        app = "tapeo",
        version = env!("CARGO_PKG_VERSION"),
        environment = config.node_env,
        "Starting Tapeo application"
    );

    // Create database pool
    info!("Connecting to database...");
    let db_pool = db::create_pool(&config.database_url, 10)
        .map_err(|e| {
            eprintln!("Failed to create database pool: {}", e);
            e
        })?;

    // Run migrations
    info!("Running database migrations...");
    let migrations_dir = std::path::Path::new("migrations");
    
    let result = database::run_migrations_with_pool(&db_pool, migrations_dir).await;
    let applied = result.map_err(|e| {
        eprintln!("Failed to run migrations: {:?}", e);
        e
    })?;
    
    info!("Applied {} migrations", applied);

    // Create admin user if needed
    info!("Checking admin user...");
    
    let auth_service = app::services::AuthService::new(db_pool.clone());
    auth_service
        .create_admin_user(&config.admin_username, &config.admin_password)
        .await
        .map_err(|e| {
            eprintln!("Failed to create admin user: {}", e);
            e
        })?;
    
    info!(user = %config.admin_username, "Admin user ready");

    // Start HTTP server
    info!(
        addr = config.listen_addr,
        "Starting HTTP server"
    );
    
    http::run_server(config, db_pool).await?;

    Ok(())
}
