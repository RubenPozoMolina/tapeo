//! Tapeo application entry point.

use std::process;

fn main() {
    dotenvy::dotenv().ok();
    
    let config = match tapeo::config::Config::load() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Failed to load configuration: {}", e);
            process::exit(1);
        }
    };

    if let Err(e) = tapeo::app::run(config) {
        eprintln!("Application error: {}", e);
        process::exit(1);
    }
}
