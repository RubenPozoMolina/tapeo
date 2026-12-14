//! Session management

use crate::db::queries as db_queries;
use crate::models::Session;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::Rng;
use std::sync::Arc;
use tokio_postgres::Client;

pub struct SessionManager {
    secret: Arc<Vec<u8>>,
    duration_hours: i64,
}

impl SessionManager {
    pub fn new(secret: Vec<u8>, duration_hours: i64) -> Self {
        Self {
            secret: Arc::new(secret),
            duration_hours,
        }
    }

    pub fn create(&self, client: &Client, user_id: i32) -> Result<Session, tokio_postgres::Error> {
        let session_id = self.generate_session_id();
        let csrf_token = self.generate_csrf_token();
        let expires_at = chrono::Utc::now()
            + chrono::Duration::hours(self.duration_hours);

        db_queries::create_session(client, &session_id, user_id, &csrf_token, &expires_at)?;

        Ok(Session::new(
            session_id,
            user_id,
            csrf_token,
            expires_at.format("%Y-%m-%d %H:%M:%S").to_string(),
        ))
    }

    pub fn get(&self, client: &Client, session_id: &str) -> Result<Option<Session>, tokio_postgres::Error> {
        db_queries::get_session(client, session_id)
    }

    pub fn delete(&self, client: &Client, session_id: &str) -> Result<(), tokio_postgres::Error> {
        db_queries::delete_session(client, session_id)
    }

    pub fn validate_csrf(&self, session: &Session, provided_token: Option<&str>) -> bool {
        match provided_token {
            Some(token) if token == session.csrf_token => true,
            _ => false,
        }
    }

    pub fn cookie_settings(&self) -> CookieSettings {
        CookieSettings {
            name: "tapeo_session".to_string(),
            path: "/".to_string(),
            http_only: true,
            secure: true,
            same_site: "Strict".to_string(),
            max_age: self.duration_hours * 3600,
        }
    }

    fn generate_session_id(&self) -> String {
        let bytes: Vec<u8> = (0..32).map(|_| rand::random::<u8>()).collect();
        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn generate_csrf_token(&self) -> String {
        let bytes: Vec<u8> = (0..32).map(|_| rand::random::<u8>()).collect();
        URL_SAFE_NO_PAD.encode(bytes)
    }
}

#[derive(Debug, Clone)]
pub struct CookieSettings {
    pub name: String,
    pub path: String,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: String,
    pub max_age: i64,
}

pub fn create_session_cookie(session: &Session, settings: &CookieSettings) -> String {
    format!(
        "{}={}; Path={}; HttpOnly; Secure; SameSite={}; Max-Age={}",
        settings.name,
        session.id,
        settings.path,
        settings.same_site,
        settings.max_age,
    )
}

pub fn get_session_id_from_request(
    request: Option<&tiny_http::Request>,
) -> Option<String> {
    let request = request?;
    
    let mut cookie_value: Option<String> = None;
    for header in request.headers() {
        if header.field.as_str() == "Cookie" {
            let cookie_header = header.value.as_str();
            for pair in cookie_header.split(';') {
                let pair = pair.trim();
                if let Some((name, value)) = pair.split_once('=') {
                    if name.trim() == "tapeo_session" {
                        cookie_value = Some(value.trim().to_string());
                        break;
                    }
                }
            }
        }
    }
    cookie_value
}
