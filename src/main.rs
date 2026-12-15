//! Tapeo application entry point.

use tapeo::config::Config;

fn main() {
    // Load .env for local development (ignored when the file is absent).
    dotenvy::dotenv().ok();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("configuration error: {}", message);
            std::process::exit(1);
        }
    };

    if let Err(error) = tapeo::server::run(config) {
        eprintln!("fatal error: {}", error);
        std::process::exit(1);
    }
}