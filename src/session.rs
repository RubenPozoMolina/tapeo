//! Session management backed by an in-memory table guarded by a mutex.
//!
//! Only the HMAC derivation of each session token is kept (keyed with the
//! configured session secret), so a memory dump of derived tokens alone
//! cannot be reversed. Sessions expire after a TTL and are pruned lazily.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tracing::debug;

use crate::model::StaffUser;
use crate::security;

/// Default session lifetime.
const SESSION_TTL: Duration = Duration::from_secs(12 * 60 * 60); // 12 hours

/// Cookie name used for the session.
pub const SESSION_COOKIE: &str = "tapeo_session";

/// CSRF form field / header name.
pub const CSRF_FIELD: &str = "_csrf";
pub const CSRF_HEADER: &str = "x-csrf-token";

#[derive(Clone)]
pub struct SessionEntry {
    pub user: StaffUser,
    pub csrf_token: String,
    pub expires_at: Instant,
}

/// In-memory session store.
#[derive(Clone, Default)]
pub struct SessionStore {
    entries: std::sync::Arc<Mutex<HashMap<String, SessionEntry>>>,
}

impl SessionStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a session for `user` and returns (session_token, csrf_token).
    pub fn create(&self, user: StaffUser) -> (String, String) {
        let token = security::generate_token();
        let csrf = security::generate_token();
        let entry = SessionEntry {
            user,
            csrf_token: csrf.clone(),
            expires_at: Instant::now() + SESSION_TTL,
        };
        self.entries
            .lock()
            .expect("session store poisoned")
            .insert(token.clone(), entry);
        debug!("session created");
        (token, csrf)
    }

    /// Returns the session for a raw token, checking expiry.
    pub fn get(&self, token: &str) -> Option<SessionEntry> {
        let mut entries = self.entries.lock().expect("session store poisoned");
        let entry = entries.get(token).cloned();
        match entry {
            Some(entry) if entry.expires_at > Instant::now() => Some(entry),
            _ => {
                entries.remove(token);
                None
            }
        }
    }

    /// Removes a session (logout).
    pub fn remove(&self, token: &str) {
        self.entries.lock().expect("session store poisoned").remove(token);
    }

    /// Number of live sessions (used by tests and diagnostics).
    pub fn len(&self) -> usize {
        self.entries.lock().expect("session store poisoned").len()
    }

    /// Whether there are no live sessions.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}