//! URL routing without a framework: a small table of routes matched by
//! method and path pattern, plus static file serving and error rendering.

use std::path::PathBuf;

use tiny_http::{Header, Request, Response};
use tracing::debug;

use crate::error::AppError;
use crate::handlers_admin;
use crate::handlers_products;
use crate::handlers_public;
use crate::repository::PostgresRepository;
use crate::service::{MenuService, OrderService, ReportService};
use crate::session::SessionStore;
use crate::template::TemplateEngine;
use crate::web;

/// Everything a route handler needs: dependencies and request context.
pub struct RouteContext {
    pub repository: PostgresRepository,
    pub order_service: OrderService,
    pub report_service: ReportService,
    pub menu_service: MenuService,
    pub sessions: SessionStore,
    pub templates: TemplateEngine,
    pub static_path: PathBuf,
    pub cookie_secure: bool,
}

type HandlerResult = Result<Response<std::io::Cursor<Vec<u8>>>, AppError>;
type HandlerFn = fn(&RouteContext, &mut Request, Vec<String>, String) -> HandlerResult;

/// One registered route.
struct Route {
    method: &'static str,
    segments: Vec<String>,
    handler: HandlerFn,
}

/// The application router.
pub struct Router {
    routes: Vec<Route>,
    context: RouteContext,
}

impl Router {
    /// Builds the full route table.
    pub fn new(context: RouteContext) -> Self {
        let routes: Vec<(&str, &str, HandlerFn)> = vec![
            // ---- public ----
            ("GET", "/", handlers_public::home),
            ("GET", "/menu", handlers_public::menu_page),
            ("GET", "/api/menu", handlers_public::menu_json),
            ("POST", "/api/orders", handlers_public::create_order),
            ("GET", "/order/{number}", handlers_public::confirmation),
            ("GET", "/health", health),
            // ---- private: authentication ----
            ("GET", "/admin/login", login_form),
            ("POST", "/admin/login", login_submit),
            ("POST", "/admin/logout", logout),
            // ---- private: area ----
            ("GET", "/admin", admin_menu),
            ("GET", "/admin/dashboard", dashboard),
            ("GET", "/admin/orders", orders_page),
            ("POST", "/admin/orders/{id}/status", order_status),
            ("GET", "/admin/reports", reports_page),
            ("GET", "/admin/categories", categories_page),
            ("GET", "/api/reports/cost", cost_report_json),
            ("GET", "/api/reports/cost/csv", cost_report_csv),
            // ---- private: product management ----
            ("GET", "/admin/products", products_page),
            ("GET", "/api/products", products_json),
            ("POST", "/api/products", create_product),
            ("PUT", "/api/products/{id}", update_product),
            ("PATCH", "/api/products/{id}/availability", toggle_availability),
            ("DELETE", "/api/products/{id}", delete_product),
            ("POST", "/api/products/{id}/restore", restore_product),
            // ---- private: category management ----
            ("POST", "/api/categories", create_category),
            ("PUT", "/api/categories/{id}", update_category),
            ("DELETE", "/api/categories/{id}", delete_category),
        ];

        Self {
            routes: routes
                .into_iter()
                .map(|(method, pattern, handler)| Route {
                    method,
                    segments: split_path(pattern),
                    handler,
                })
                .collect(),
            context,
        }
    }

    /// Dispatches a request. Never panics: every failure becomes a response.
    pub fn dispatch(&self, request: &mut Request) -> Response<std::io::Cursor<Vec<u8>>> {
        let method = request.method().as_str().to_string();
        let url = request.url().to_string();
        // HEAD is an idempotent read: treat it as GET for routing. tiny_http
        // then discards the body, leaving correct headers (and status).
        let method = if method == "HEAD" { "GET".to_string() } else { method };
        let (path_only, query) = match url.split_once('?') {
            Some((path, query)) => (path.to_string(), query.to_string()),
            None => (url.clone(), String::new()),
        };

        if method == "GET" && path_only.starts_with("/static/") {
            return self.serve_static(&path_only);
        }

        let segments = split_path(&path_only);
        for candidate in &self.routes {
            if candidate.method != method.as_str() {
                continue;
            }
            if let Some(params) = match_segments(&candidate.segments, &segments) {
                debug!(method, path = %path_only, "routing");
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    (candidate.handler)(&self.context, request, params, query)
                }));
                return match result {
                    Ok(Ok(response)) => response,
                    Ok(Err(error)) => self.error_response(&error, request, &path_only),
                    Err(_) => {
                        tracing::error!(path = %path_only, "handler panicked; returning 500");
                        self.error_response(&AppError::Internal("internal error".into()), request, &path_only)
                    }
                };
            }
        }

        self.error_response(&AppError::NotFound("page not found".into()), request, &path_only)
    }

    /// Serves a file from the static directory, rejecting path traversal.
    fn serve_static(&self, request_path: &str) -> Response<std::io::Cursor<Vec<u8>>> {
        let relative = &request_path["/static/".len()..];
        let candidate = self.context.static_path.join(relative);

        // Canonicalize and ensure the result stays inside the static directory.
        let canonical_root = self.context.static_path.canonicalize();
        let canonical_file = candidate.canonicalize();
        let inside = match (&canonical_root, &canonical_file) {
            (Ok(root), Ok(file)) => file.starts_with(root) && file.is_file(),
            _ => false,
        };
        if !inside {
            return self.static_error(404, "not found");
        }

        match std::fs::read(&candidate) {
            Ok(body) => {
                let content_type = content_type_for(relative);
                let mut response = Response::from_data(body).with_status_code(200);
                if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()) {
                    response.add_header(header);
                }
                response
            }
            Err(_) => self.static_error(404, "not found"),
        }
    }

    /// Minimal error response for static file misses.
    fn static_error(&self, status: u16, message: &str) -> Response<std::io::Cursor<Vec<u8>>> {
        web::text_response(status, message.to_string(), "text/plain; charset=utf-8")
    }

    /// Maps an error to JSON for API paths and HTML for page paths.
    fn error_response(
        &self,
        error: &AppError,
        _request: &Request,
        path: &str,
    ) -> Response<std::io::Cursor<Vec<u8>>> {
        if error.is_internal() {
            tracing::error!(path, error = %error, "request failed");
        } else {
            tracing::debug!(path, error = %error, "request rejected");
        }

        // Anonymous access to private pages redirects to the login page.
        if matches!(error, AppError::Unauthorized(_)) && !path.starts_with("/api/") {
            return redirect_response("/admin/login", None);
        }

        if path.starts_with("/api/") {
            return web::error_response(error);
        }
        web::text_response(error.status_code(), error_page_html(error), "text/html; charset=utf-8")
    }
}

/// Splits a path into non-empty segments.
fn split_path(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| segment.to_string())
        .collect()
}

/// Matches request segments against a route pattern; `{name}` captures.
fn match_segments(pattern: &[String], segments: &[String]) -> Option<Vec<String>> {
    if pattern.len() != segments.len() {
        return None;
    }
    let mut captured = Vec::new();
    for (pattern_segment, request_segment) in pattern.iter().zip(segments.iter()) {
        if let Some(name) = pattern_segment.strip_prefix('{') {
            let _ = name;
            if request_segment.is_empty() {
                return None;
            }
            captured.push(request_segment.clone());
        } else if pattern_segment != request_segment {
            return None;
        }
    }
    Some(captured)
}

/// Content type for a static file extension.
fn content_type_for(path: &str) -> &'static str {
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    match extension {
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "json" => "application/json; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

// ---------------------------------------------------------------- route handlers
// Each handler has the signature fn(&RouteContext, &mut Request, Vec<String>, String).

fn health(context: &RouteContext, _request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    match context.repository.health_check() {
        Ok(()) => Ok(web::json_response(200, &serde_json::json!({ "status": "ok" }))),
        Err(error) => {
            tracing::warn!(error = %error, "health check failed");
            Ok(web::json_response(503, &serde_json::json!({ "status": "unavailable" })))
        }
    }
}

fn login_form(context: &RouteContext, request: &mut Request, _params: Vec<String>, query: String) -> HandlerResult {
    // Already-authenticated visitors go straight to the administration menu.
    if let Some(token) = handlers_admin::session_token_from(request) {
        if context.sessions.get(&token).is_some() {
            return Ok(redirect_response("/admin", None));
        }
    }
    // After a logout the browser lands here with ?logged_out=1: confirm it.
    let logged_out = web::parse_query(&query).contains_key("logged_out");
    handlers_admin::login_page_with_notice(
        &context.templates,
        None,
        None,
        logged_out.then_some("You have been logged out."),
    )
}

fn login_submit(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    let body = web::read_body(request)
        .map_err(|e| AppError::BadRequest(format!("cannot read body: {}", e)))?;
    let form = web::parse_form(&body);
    let username = form.get("username").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();

    match handlers_admin::authenticate(&context.repository, &context.sessions, &username, &password)? {
        handlers_admin::LoginOutcome::Success { session_token, .. } => Ok(redirect_response(
            "/admin",
            Some(web::session_cookie_value(&session_token, context.cookie_secure)),
        )),
        handlers_admin::LoginOutcome::Failure(message) => {
            let previous = (!username.is_empty()).then_some(username.as_str());
            Ok(handlers_admin::login_page(&context.templates, Some(&message), previous)?)
        }
    }
}

fn logout(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    if let Some(token) = handlers_admin::session_token_from(request) {
        context.sessions.remove(&token);
    }
    let mut response = redirect_response("/admin/login?logged_out=1", None);
    if let Ok(header) = Header::from_bytes(&b"Set-Cookie"[..], web::clear_session_cookie(context.cookie_secure).as_bytes()) {
        response.add_header(header);
    }
    Ok(response)
}

fn admin_menu(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_admin::require_user(request, &context.sessions)?;
    handlers_admin::admin_menu(&context.templates, request, &context.sessions)
}

fn dashboard(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_admin::require_user(request, &context.sessions)?;
    handlers_admin::dashboard(&context.templates, request, &context.sessions, &context.repository)
}

fn orders_page(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_admin::require_user(request, &context.sessions)?;
    handlers_admin::orders_page(&context.templates, request, &context.sessions, &context.repository)
}

fn order_status(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let order_id: i32 = params
        .first()
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| AppError::BadRequest("invalid order id".into()))?;
    handlers_admin::update_order_status(request, &context.sessions, &context.repository, order_id)
}

fn reports_page(context: &RouteContext, request: &mut Request, _params: Vec<String>, query: String) -> HandlerResult {
    handlers_admin::require_user(request, &context.sessions)?;
    handlers_admin::reports_page(&context.templates, request, &context.sessions, &context.report_service, &query)
}

fn cost_report_json(context: &RouteContext, request: &mut Request, _params: Vec<String>, query: String) -> HandlerResult {
    handlers_admin::cost_report_json(request, &context.sessions, &context.report_service, &query)
}

fn cost_report_csv(context: &RouteContext, request: &mut Request, _params: Vec<String>, query: String) -> HandlerResult {
    handlers_admin::cost_report_csv(request, &context.sessions, &context.report_service, &query)
}

// ---- product & category management

fn products_page(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_products::products_page(&context.templates, request, &context.sessions, &context.menu_service)
}

fn categories_page(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_products::categories_page(&context.templates, request, &context.sessions, &context.menu_service)
}

fn products_json(context: &RouteContext, request: &mut Request, _params: Vec<String>, query: String) -> HandlerResult {
    handlers_products::products_json(request, &context.sessions, &context.menu_service, &query)
}

fn create_product(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_products::create_product(request, &context.sessions, &context.menu_service)
}

fn update_product(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let id = parse_id_param(&params)?;
    handlers_products::update_product(request, &context.sessions, &context.menu_service, id)
}

fn toggle_availability(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let id = parse_id_param(&params)?;
    handlers_products::toggle_product_availability(request, &context.sessions, &context.menu_service, id)
}

fn delete_product(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let id = parse_id_param(&params)?;
    handlers_products::delete_product(request, &context.sessions, &context.menu_service, id)
}

fn restore_product(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let id = parse_id_param(&params)?;
    handlers_products::restore_product(request, &context.sessions, &context.menu_service, id)
}

fn create_category(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> HandlerResult {
    handlers_products::create_category(request, &context.sessions, &context.menu_service)
}

fn update_category(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let id = parse_id_param(&params)?;
    handlers_products::update_category(request, &context.sessions, &context.menu_service, id)
}

fn delete_category(context: &RouteContext, request: &mut Request, params: Vec<String>, _query: String) -> HandlerResult {
    let id = parse_id_param(&params)?;
    handlers_products::delete_category(request, &context.sessions, &context.menu_service, id)
}

/// Parses the first path parameter as a positive integer id.
fn parse_id_param(params: &[String]) -> Result<i32, AppError> {
    params
        .first()
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|id| *id > 0)
        .ok_or_else(|| AppError::BadRequest("invalid id".into()))
}

/// Builds a 303 See Other redirect response.
fn redirect_response(location: &str, set_cookie: Option<String>) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut response = Response::from_data(Vec::new()).with_status_code(303);
    if let Ok(header) = Header::from_bytes(&b"Location"[..], location.as_bytes()) {
        response.add_header(header);
    }
    if let Some(cookie) = set_cookie {
        if let Ok(header) = Header::from_bytes(&b"Set-Cookie"[..], cookie.as_bytes()) {
            response.add_header(header);
        }
    }
    response
}

/// Minimal styled HTML error page for page requests.
fn error_page_html(error: &AppError) -> String {
    let status = error.status_code();
    let title = match status {
        401 => "Authentication required",
        404 => "Page not found",
        422 => "Validation failed",
        400 => "Bad request",
        _ => "Server error",
    };
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{status} {title} — Tapeo</title><link rel=\"stylesheet\" href=\"/static/css/base.css\"></head><body class=\"page-error\"><main class=\"error-main\"><h1 class=\"error-title\">{status}</h1><p class=\"error-message\">{message}</p><a class=\"btn btn-primary\" href=\"/\">Back to the shop</a></main></body></html>",
        status = status,
        title = crate::template::escape_html(title),
        message = crate::template::escape_html(&error.to_string()),
    )
}