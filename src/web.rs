//! HTTP plumbing shared by all handlers: request/response helpers,
//! cookie parsing, JSON rendering and error mapping.

use std::collections::HashMap;

use serde_json::{json, Value};
use tiny_http::{Header, Request, Response};

use crate::error::AppError;

/// Maximum accepted request body size (64 KiB) — guards against abuse.
pub const MAX_BODY_SIZE: usize = 64 * 1024;

/// Builds a JSON response with the given status code.
pub fn json_response(status: u16, value: &Value) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    respond_with(status, body, "application/json; charset=utf-8")
}

/// Builds a plain-text or HTML response.
pub fn text_response(status: u16, body: String, content_type: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    respond_with(status, body.into_bytes(), content_type)
}

/// Builds a response with an arbitrary body and content type.
pub fn respond_with(
    status: u16,
    body: Vec<u8>,
    content_type: &str,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut response = Response::from_data(body).with_status_code(status);
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()) {
        response.add_header(header);
    }
    if let Ok(header) = Header::from_bytes(&b"X-Content-Type-Options"[..], &b"nosniff"[..]) {
        response.add_header(header);
    }
    response
}

/// Maps an [`AppError`] to its HTTP response. Validation errors become a
/// JSON object with per-field messages for API callers; HTML pages receive a
/// minimal styled error document (the router decides which shape to use via
/// `error_page`).
pub fn error_response(error: &AppError) -> Response<std::io::Cursor<Vec<u8>>> {
    let status = error.status_code();
    match error {
        AppError::Validation(errors) => {
            let mut fields = serde_json::Map::new();
            for validation_error in errors {
                fields.insert(
                    validation_error.field.clone(),
                    json!(validation_error.message),
                );
            }
            json_response(status, &json!({ "error": "validation_failed", "fields": fields }))
        }
        _ => json_response(status, &json!({ "error": error.to_string() })),
    }
}

/// Reads the whole request body, enforcing [`MAX_BODY_SIZE`].
pub fn read_body(request: &mut Request) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut body = Vec::new();
    request.as_reader().take(MAX_BODY_SIZE as u64).read_to_end(&mut body)?;
    Ok(body)
}

/// Parses the `Cookie` header into name/value pairs.
pub fn parse_cookies(request: &Request) -> HashMap<String, String> {
    let mut cookies = HashMap::new();
    for header in request.headers() {
        if header.field.equiv("cookie") {
            let value: String = header.value.as_str().to_string();
            for pair in value.split(';') {
                if let Some((name, value)) = pair.split_once('=') {
                    cookies.insert(name.trim().to_string(), value.trim().to_string());
                }
            }
        }
    }
    cookies
}

/// Decodes one `application/x-www-form-urlencoded` component: `+` means a
/// space and `%XX` sequences become their bytes. A literal plus sign arrives
/// percent-encoded (`%2B`), so replacing before decoding is safe.
fn decode_form_component(component: &str) -> String {
    urlencoding::decode(&component.replace('+', " ")).unwrap_or_default().into_owned()
}

/// Parses an `application/x-www-form-urlencoded` body.
pub fn parse_form(body: &[u8]) -> HashMap<String, String> {
    let mut fields = HashMap::new();
    let text = String::from_utf8_lossy(body);
    for pair in text.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        fields.insert(decode_form_component(name), decode_form_component(value));
    }
    fields
}

/// Parses a query string (`a=1&b=2`) into a map (last value wins).
pub fn parse_query(query: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        params.insert(decode_form_component(name), decode_form_component(value));
    }
    params
}

/// Builds a `Set-Cookie` header value for the session cookie.
pub fn session_cookie_value(token: &str, secure: bool) -> String {
    let mut value = format!("{}={}; Path=/; HttpOnly; SameSite=Strict", crate::session::SESSION_COOKIE, token);
    if secure {
        value.push_str("; Secure");
    }
    value
}

/// Builds a `Set-Cookie` header that clears the session cookie.
pub fn clear_session_cookie(secure: bool) -> String {
    let mut value = format!("{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0", crate::session::SESSION_COOKIE);
    if secure {
        value.push_str("; Secure");
    }
    value
}