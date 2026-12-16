//! Handlers for the private product and category management area.
//!
//! Every mutating endpoint requires an authenticated session and a valid CSRF
//! token (checked inside the handlers, so no route can forget it), and records
//! an audit entry with the acting username through the service layer.

use std::collections::HashMap;

use serde_json::json;
use tiny_http::{Request, Response};

use crate::error::{AppError, AppResult};
use crate::model::{CategoryForm, ProductForm, ProductListQuery, StaffUser};
use crate::security;
use crate::service::{MenuService, ProductDeletion};
use crate::session::{SessionStore, CSRF_FIELD};
use crate::template::{escape_html, TemplateEngine};
use crate::web;

/// Outcome of a mutating request: a JSON reply consumed by the admin UI.
enum MutationReply {
    Json(u16, serde_json::Value),
}

// ---------------------------------------------------------------- page rendering

/// Serves the product management page.
pub fn products_page(
    templates: &TemplateEngine,
    request: &Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let csrf_token = csrf_token_of(request, sessions);
    let categories = menu_service.list_categories()?;
    let products = menu_service.list_products(&ProductListQuery::default())?;

    let mut context = admin_context(&user);
    context.insert("page_title".into(), "Products — Tapeo administration".into());
    context.insert("body_class".into(), "page-products".into());
    context.insert("csrf_token".into(), csrf_token);
    context.insert("categories_json".into(), json_to_attribute(&categories));
    context.insert("products_json".into(), json_to_attribute(&products));
    context.insert("products_empty".into(), if products.is_empty() { "true" } else { "" }.to_string());
    Ok(web::text_response(200, templates.render("products", &context)?, "text/html; charset=utf-8"))
}

/// Serves the category management page.
pub fn categories_page(
    templates: &TemplateEngine,
    request: &Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let csrf_token = csrf_token_of(request, sessions);
    let categories = menu_service.list_categories()?;

    let mut context = admin_context(&user);
    context.insert("page_title".into(), "Categories — Tapeo administration".into());
    context.insert("body_class".into(), "page-categories".into());
    context.insert("csrf_token".into(), csrf_token);
    context.insert("categories_json".into(), json_to_attribute(&categories));
    context.insert("categories_empty".into(), if categories.is_empty() { "true" } else { "" }.to_string());
    Ok(web::text_response(200, templates.render("categories", &context)?, "text/html; charset=utf-8"))
}

// ---------------------------------------------------------------- product API

/// `GET /api/products` — JSON list with search, filters, sorting, pagination.
pub fn products_json(
    request: &Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    query: &str,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    require_user(request, sessions)?;
    let params = web::parse_query(query);
    let list_query = ProductListQuery {
        search: params.get("q").cloned().unwrap_or_default(),
        category_id: params.get("category_id").cloned().unwrap_or_default(),
        availability: params.get("availability").cloned().unwrap_or_default(),
        sort: params.get("sort").cloned().unwrap_or_default(),
        direction: params.get("direction").cloned().unwrap_or_default(),
        page: params.get("page").and_then(|value| value.parse().ok()).unwrap_or(1),
    };
    let products = menu_service.list_products(&list_query)?;
    Ok(web::json_response(200, &json!({ "products": products })))
}

/// `POST /api/products` — create a product.
pub fn create_product(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let form = read_form_with_csrf(request, sessions)?;
    let product_form = ProductForm::from_form(&form);

    match menu_service.create_product(&user.username, &product_form) {
        Ok(id) => Ok(MutationReply::Json(201, json!({ "id": id })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

/// `PUT /api/products/{id}` — update a product.
pub fn update_product(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    product_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let form = read_form_with_csrf(request, sessions)?;
    let product_form = ProductForm::from_form(&form);

    match menu_service.update_product(&user.username, product_id, &product_form) {
        Ok(()) => Ok(MutationReply::Json(200, json!({ "ok": true })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

/// `PATCH /api/products/{id}/availability` — quick availability toggle.
pub fn toggle_product_availability(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    product_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let form = read_form_with_csrf(request, sessions)?;
    let available = matches!(form.get("available").map(String::as_str), Some("1") | Some("true") | Some("on"));

    match menu_service.set_availability(&user.username, product_id, available) {
        Ok(()) => Ok(MutationReply::Json(200, json!({ "ok": true, "available": available })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

/// `DELETE /api/products/{id}` — delete (or archive when referenced).
pub fn delete_product(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    product_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let form = read_form_with_csrf(request, sessions)?;
    let _ = form;

    match menu_service.remove_product(&user.username, product_id) {
        Ok(ProductDeletion::Deleted) => Ok(MutationReply::Json(200, json!({ "action": "deleted" })).into_response()),
        Ok(ProductDeletion::Archived) => Ok(MutationReply::Json(200, json!({ "action": "archived" })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

/// `POST /api/products/{id}/restore` — restore an archived product.
pub fn restore_product(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    product_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let _form = read_form_with_csrf(request, sessions)?;

    match menu_service.restore_product(&user.username, product_id) {
        Ok(()) => Ok(MutationReply::Json(200, json!({ "ok": true })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

// ---------------------------------------------------------------- category API

/// `POST /api/categories` — create a category.
pub fn create_category(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let form = read_form_with_csrf(request, sessions)?;
    let category_form = CategoryForm::from_form(&form);

    match menu_service.create_category(&user.username, &category_form) {
        Ok(id) => Ok(MutationReply::Json(201, json!({ "id": id })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

/// `PUT /api/categories/{id}` — rename / reorder / show / hide.
pub fn update_category(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    category_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let form = read_form_with_csrf(request, sessions)?;
    let category_form = CategoryForm::from_form(&form);
    let hidden = match form.get("hidden").map(String::as_str) {
        Some("1") | Some("true") | Some("on") => Some(true),
        Some("0") | Some("false") | Some("off") => Some(false),
        _ => None,
    };

    match menu_service.update_category(&user.username, category_id, &category_form, hidden) {
        Ok(()) => Ok(MutationReply::Json(200, json!({ "ok": true })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

/// `DELETE /api/categories/{id}` — delete only when empty.
pub fn delete_category(
    request: &mut Request,
    sessions: &SessionStore,
    menu_service: &MenuService,
    category_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let _form = read_form_with_csrf(request, sessions)?;

    match menu_service.delete_category(&user.username, category_id) {
        Ok(()) => Ok(MutationReply::Json(200, json!({ "ok": true })).into_response()),
        Err(error) => Ok(error.into_json_response()),
    }
}

// ---------------------------------------------------------------------- helpers

/// Resolves the authenticated user or fails with 401.
fn require_user(request: &Request, sessions: &SessionStore) -> AppResult<StaffUser> {
    let token = web::parse_cookies(request)
        .get(crate::session::SESSION_COOKIE)
        .cloned()
        .ok_or_else(|| AppError::Unauthorized("authentication required".into()))?;
    sessions
        .get(&token)
        .map(|entry| entry.user)
        .ok_or_else(|| AppError::Unauthorized("session expired, please log in again".into()))
}

/// Reads the request form body and verifies the CSRF token.
///
/// Accepts the token as a form field (`_csrf`) or an `X-CSRF-Token` header.
fn read_form_with_csrf(
    request: &mut Request,
    sessions: &SessionStore,
) -> AppResult<HashMap<String, String>> {
    let body = web::read_body(request).unwrap_or_default();
    let form = web::parse_form(&body);
    let submitted = form
        .get(CSRF_FIELD)
        .cloned()
        .or_else(|| csrf_header_of(request))
        .unwrap_or_default();

    let token = web::parse_cookies(request)
        .get(crate::session::SESSION_COOKIE)
        .cloned()
        .ok_or_else(|| AppError::Unauthorized("authentication required".into()))?;
    let Some(entry) = sessions.get(&token) else {
        return Err(AppError::Unauthorized("session expired".into()));
    };
    if submitted.is_empty() || !security::tokens_equal(&submitted, &entry.csrf_token) {
        tracing::warn!("CSRF check failed on product/category mutation");
        return Err(AppError::Unauthorized("CSRF check failed".into()));
    }
    Ok(form)
}

/// Extracts the CSRF token from the `X-CSRF-Token` header, if present.
fn csrf_header_of(request: &Request) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|header| header.field.equiv("x-csrf-token"))
        .map(|header| header.value.as_str().to_string())
}

/// Reads the CSRF token belonging to the current session.
fn csrf_token_of(request: &Request, sessions: &SessionStore) -> String {
    web::parse_cookies(request)
        .get(crate::session::SESSION_COOKIE)
        .and_then(|token| sessions.get(token))
        .map(|entry| entry.csrf_token)
        .unwrap_or_default()
}

/// Base template context for management pages.
fn admin_context(user: &StaffUser) -> HashMap<String, String> {
    let mut context = HashMap::new();
    context.insert("brand".into(), "Tapeo".into());
    context.insert("year".into(), chrono::Utc::now().format("%Y").to_string());
    context.insert("username".into(), user.username.clone());
    context
}

fn json_to_string<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_string())
}

/// JSON serialised and HTML-escaped so it can be embedded inside a quoted
/// HTML attribute: the browser un-escapes entity references when reading a
/// dataset property, so `JSON.parse(el.dataset.x)` receives valid JSON again.
fn json_to_attribute<T: serde::Serialize>(value: &T) -> String {
    escape_html(&json_to_string(value))
}

impl MutationReply {
    fn into_response(self) -> Response<std::io::Cursor<Vec<u8>>> {
        match self {
            MutationReply::Json(status, value) => web::json_response(status, &value),
        }
    }
}

impl AppError {
    /// Renders this error as the JSON shape used by the management API:
    /// validation errors carry per-field messages under `fields`.
    fn into_json_response(self) -> Response<std::io::Cursor<Vec<u8>>> {
        web::error_response(&self)
    }
}

// Keep `escape_html` referenced so the import stays meaningful if templates
// change; unused imports would otherwise warn.
#[allow(dead_code)]
fn _unused_escape_guard(value: &str) -> String {
    escape_html(value)
}