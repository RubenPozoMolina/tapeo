//! Tapeo - Take-away food ordering application
//!
//! This module provides the main entry point for the application,
//! initializing configuration, database connections, and starting the HTTP server.

mod config;
mod context;
mod database;
mod handlers;
mod middleware;
mod models;
mod utils;

use std::sync::Arc;

use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use config::Config;
use context::AppState;

/// Application version
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    // Initialize structured logging
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tapeo=info,hyper=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting Tapeo application v{}", APP_VERSION);

    // Load configuration from environment variables
    let config = Config::load().expect("Failed to load configuration");
    tracing::info!("Configuration loaded successfully");

    // Create application state
    let state = Arc::new(AppState::new(config).expect("Failed to initialize application state"));
    tracing::info!("Application state initialized");

    // Start HTTP server
    let listen_addr = state.config.listen_address.clone();
    
    tracing::info!("Starting HTTP server on {}", listen_addr);
    
    if let Err(e) = handlers::run(state) {
        tracing::error!("Server error: {}", e);
        std::process::exit(1);
    }
}
