//! Unit tests for the pure request/response helper layer (`tapeo::web`),
//! the template engine, the security primitives, the in-memory session store
//! and the date/time parsing helpers. These tests do not need a database or
//! a network: they exercise deterministic logic only.

use std::collections::HashMap;

use tapeo::model::StaffUser;
use tapeo::repository;
use tapeo::security;
use tapeo::session::SessionStore;
use tapeo::template::escape_html;
use tapeo::web;

// ---------------------------------------------------------------- query/form parsing

#[test]
fn parse_query_reads_simple_pairs() {
    let params = web::parse_query("from=2026-01-01&to=2026-01-31");
    assert_eq!(params.get("from").map(String::as_str), Some("2026-01-01"));
    assert_eq!(params.get("to").map(String::as_str), Some("2026-01-31"));
}

#[test]
fn parse_query_handles_empty_and_malformed_input() {
    assert!(web::parse_query("").is_empty());
    assert!(web::parse_query("&&&").is_empty());
    // A pair without '=' yields an empty value; repeated keys: last wins.
    let params = web::parse_query("flag&flag=second");
    assert_eq!(params.get("flag").map(String::as_str), Some("second"));
}

#[test]
fn parse_query_decodes_percent_encoding() {
    let params = web::parse_query("q=paella%20valenciana");
    assert_eq!(
        params.get("q").map(String::as_str),
        Some("paella valenciana")
    );
}

#[test]
fn parse_form_reads_url_encoded_bodies() {
    let body = b"username=admin&password=a%20b%26c&_csrf=abc123";
    let fields = web::parse_form(body);
    assert_eq!(fields.get("username").map(String::as_str), Some("admin"));
    assert_eq!(fields.get("password").map(String::as_str), Some("a b&c"));
    assert_eq!(fields.get("_csrf").map(String::as_str), Some("abc123"));
}

#[test]
fn parse_form_and_query_decode_plus_as_space() {
    // Browsers encode spaces as "+" in url-encoded bodies and queries.
    let fields = web::parse_form(b"name=Patatas+Bravas&note=a%2Bb");
    assert_eq!(fields.get("name").map(String::as_str), Some("Patatas Bravas"));
    assert_eq!(fields.get("note").map(String::as_str), Some("a+b"));

    let params = web::parse_query("q=paella+valenciana&exact=a+b+c");
    assert_eq!(params.get("q").map(String::as_str), Some("paella valenciana"));
    assert_eq!(params.get("exact").map(String::as_str), Some("a b c"));
}

// ---------------------------------------------------------------- session cookies

#[test]
fn session_cookie_carries_hardening_flags() {
    let cookie = web::session_cookie_value("token-abc", false);
    assert!(cookie.starts_with("tapeo_session=token-abc;"));
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Strict"));
    assert!(!cookie.contains("Secure"));
}

#[test]
fn session_cookie_can_be_marked_secure() {
    let cookie = web::session_cookie_value("token-abc", true);
    assert!(cookie.contains("Secure"));
}

#[test]
fn clear_session_cookie_expires_immediately() {
    let cookie = web::clear_session_cookie(false);
    assert!(cookie.contains("tapeo_session=;"));
    assert!(cookie.contains("Max-Age=0"));
}

// ---------------------------------------------------------------- HTML escaping

#[test]
fn escape_html_covers_every_dangerous_character() {
    assert_eq!(
        escape_html("<script>alert('x&y')</script>"),
        "&lt;script&gt;alert(&#x27;x&amp;y&#x27;)&lt;/script&gt;"
    );
}

#[test]
fn escape_html_passes_plain_text_through() {
    assert_eq!(
        escape_html("Croquetas de jamón 100%"),
        "Croquetas de jamón 100%"
    );
}

// ---------------------------------------------------------------- passwords

#[test]
fn argon2_hash_is_salted_and_verifiable() {
    let hash = security::hash_password("correct horse battery staple");
    assert!(security::verify_password(
        "correct horse battery staple",
        &hash
    ));
    assert!(!security::verify_password("wrong password", &hash));
    // Two hashes of the same password differ (unique salt).
    assert_ne!(
        security::hash_password("same"),
        security::hash_password("same")
    );
}

#[test]
fn verify_password_never_panics_on_garbage_input() {
    assert!(!security::verify_password("anything", ""));
    assert!(!security::verify_password("anything", "not-a-valid-hash"));
    assert!(!security::verify_password("", "$argon2id$garbage"));
}

// ---------------------------------------------------------------- tokens

#[test]
fn generated_tokens_are_long_and_unique() {
    let tokens: std::collections::HashSet<String> =
        (0..64).map(|_| security::generate_token()).collect();
    assert_eq!(tokens.len(), 64, "tokens must be unique");
    for token in tokens {
        assert!(token.len() >= 32, "tokens must carry enough entropy");
    }
}

#[test]
fn derived_tokens_bind_token_to_secret() {
    let derived = security::derive_token("secret-a", "token");
    assert_eq!(derived, security::derive_token("secret-a", "token"));
    assert_ne!(derived, security::derive_token("secret-b", "token"));
    assert!(security::tokens_equal(
        &derived,
        &security::derive_token("secret-a", "token")
    ));
    assert!(!security::tokens_equal(
        &derived,
        &security::derive_token("secret-a", "other")
    ));
}

// ---------------------------------------------------------------- session store

fn staff_user() -> StaffUser {
    StaffUser {
        id: 1,
        username: "admin".to_string(),
    }
}

#[test]
fn session_store_round_trips_created_sessions() {
    let store = SessionStore::new();
    assert!(store.is_empty());

    let (token, csrf) = store.create(staff_user());
    assert_ne!(token, csrf, "session and CSRF tokens must differ");

    let entry = store.get(&token).expect("live session must resolve");
    assert_eq!(entry.user.username, "admin");
    assert_eq!(entry.csrf_token, csrf);
    assert_eq!(store.len(), 1);
}

#[test]
fn session_store_rejects_unknown_tokens() {
    let store = SessionStore::new();
    store.create(staff_user());
    assert!(store.get("not-a-known-token").is_none());
}

#[test]
fn session_store_remove_logs_out_a_session() {
    let store = SessionStore::new();
    let (token, _csrf) = store.create(staff_user());
    assert!(store.get(&token).is_some());

    store.remove(&token);
    assert!(store.get(&token).is_none());
    assert!(store.is_empty());
    // Removing an unknown token is harmless.
    store.remove("never-existed");
}

#[test]
fn session_store_sessions_survive_repeated_lookups() {
    let store = SessionStore::new();
    let (token, _) = store.create(staff_user());
    for _ in 0..100 {
        assert!(store.get(&token).is_some());
    }
    assert_eq!(store.len(), 1);
}

// ---------------------------------------------------------------- date/time parsing

#[test]
fn parse_timestamp_accepts_naive_and_rfc3339_input() {
    let naive = repository::parse_timestamp("2026-12-15T13:30").expect("naive parses");
    assert_eq!(
        naive.format("%Y-%m-%d %H:%M").to_string(),
        "2026-12-15 13:30"
    );

    let utc = repository::parse_timestamp("2026-12-15T13:30:00Z").expect("UTC parses");
    assert_eq!(utc.format("%Y-%m-%d %H:%M").to_string(), "2026-12-15 13:30");
}

#[test]
fn parse_timestamp_rejects_garbage() {
    assert!(repository::parse_timestamp("").is_none());
    assert!(repository::parse_timestamp("tomorrow").is_none());
    assert!(repository::parse_timestamp("2026-13-45T99:99").is_none());
}

#[test]
fn parse_date_requires_exact_calendar_format() {
    let date = repository::parse_date("2026-12-15").expect("valid date parses");
    assert_eq!(date.format("%Y-%m-%d").to_string(), "2026-12-15");

    assert!(repository::parse_date("").is_none());
    assert!(repository::parse_date("not-a-date").is_none());
    assert!(repository::parse_date("2026-02-30").is_none());
    assert!(repository::parse_date("2026-12-15T10:00").is_none());
}

// ---------------------------------------------------------------- template engine

#[test]
fn template_engine_renders_and_substitutes_all_keys() {
    let dir = std::env::temp_dir().join(format!("tapeo-template-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("greeting.html"),
        "<p>Hello {{name}}, you ordered {{items}} item(s).</p>",
    )
    .unwrap();

    let engine = tapeo::template::TemplateEngine::new(dir.to_str().unwrap());
    let mut context = HashMap::new();
    context.insert("name".into(), "Ana".into());
    context.insert("items".into(), "3".into());
    let rendered = engine.render("greeting", &context).unwrap();
    assert_eq!(rendered, "<p>Hello Ana, you ordered 3 item(s).</p>");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn template_engine_reports_missing_templates() {
    let dir = std::env::temp_dir().join(format!("tapeo-template-missing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let engine = tapeo::template::TemplateEngine::new(dir.to_str().unwrap());
    let context = HashMap::new();
    assert!(engine.render("does-not-exist", &context).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
