//! Shared tokio runtime used for database access.
//!
//! The HTTP server is synchronous (`tiny_http` worker threads). Those threads
//! run **outside** the tokio runtime, so calling `block_on` from a request
//! handler is safe and does not block inside asynchronous code. The runtime is
//! created once at startup and shared through a `Handle`.

use std::sync::OnceLock;

use tokio::runtime::{Handle, Runtime};

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// Returns the process-wide tokio runtime handle.
pub fn handle() -> Handle {
    RUNTIME
        .get()
        .expect("runtime must be initialized before serving requests")
        .handle()
        .clone()
}

/// Blocks the *current thread* on an async future. Only valid from threads
/// that are not inside the runtime (tiny_http workers, main).
pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    handle().block_on(future)
}

/// Initializes the global runtime with `worker_threads` workers.
///
/// Idempotent: subsequent calls are ignored.
pub fn init(worker_threads: usize) {
    let runtime = Runtime::new().expect("cannot create tokio runtime");
    let _ = RUNTIME.set(runtime);
    tracing::debug!(worker_threads, "tokio runtime initialized");
}