//! Structured logging setup.
//!
//! The application never uses `println!` for diagnostics; every log line is
//! emitted through the `tracing` facade. In JSON mode (`TAPEO_LOG_FORMAT=json`)
//! logs are machine-readable for containers; in human mode they are compact.

use tracing_subscriber::{fmt, EnvFilter};

/// Initializes the global subscriber based on `RUST_LOG` and
/// `TAPEO_LOG_FORMAT` (`json` or `text`, default `text`).
pub fn init() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,warn"));

    let use_json = std::env::var("TAPEO_LOG_FORMAT")
        .map(|value| value.trim().eq_ignore_ascii_case("json"))
        .unwrap_or(false);

    if use_json {
        fmt()
            .with_env_filter(filter)
            .json()
            .init();
    } else {
        fmt()
            .with_env_filter(filter)
            .compact()
            .init();
    }
}