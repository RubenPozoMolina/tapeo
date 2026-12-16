//! Handlers for the private staff area: login, logout, administration
//! menu, dashboard, orders and cost reports.

use std::collections::HashMap;

use serde_json::json;
use tiny_http::{Request, Response};

use crate::error::{AppError, AppResult};
use crate::model::{AdminOrder, StaffUser, ORDER_STATUSES};
use crate::repository::PostgresRepository;
use crate::security;
use crate::service::ReportService;
use crate::session::{SessionStore, CSRF_FIELD};
use crate::template::{escape_html, TemplateEngine};
use crate::web;

/// Outcome of processing a login attempt.
pub enum LoginOutcome {
    /// Successful: session token to set in a cookie.
    Success { session_token: String },
    /// Failed: message to show on the login form.
    Failure(String),
}

/// Verifies credentials and creates a session when they match.
///
/// A generic message is returned for both unknown users and wrong passwords
/// to avoid user enumeration.
pub fn authenticate(
    repository: &PostgresRepository,
    sessions: &SessionStore,
    username: &str,
    password: &str,
) -> AppResult<LoginOutcome> {
    let username = username.trim();
    let stored_hash = repository.staff_password_hash(username)?;
    match stored_hash {
        Some(hash) if security::verify_password(password, &hash) => {
            let user = StaffUser {
                id: 0,
                username: username.to_string(),
            };
            let (session_token, _csrf) = sessions.create(user);
            Ok(LoginOutcome::Success { session_token })
        }
        None => {
            tracing::warn!(username, "failed staff login attempt");
            Ok(LoginOutcome::Failure("Invalid username or password.".to_string()))
        }
        Some(_) => {
            tracing::warn!(username, "failed staff login attempt");
            Ok(LoginOutcome::Failure("Invalid username or password.".to_string()))
        }
    }
}

/// Renders the login page, optionally with an error message or a
/// "you have been logged out" confirmation banner.
///
/// When a login attempt failed, the submitted username is echoed back into
/// the form so the visitor does not have to retype it (the password never is).
pub fn login_page(
    templates: &TemplateEngine,
    error: Option<&str>,
    previous_username: Option<&str>,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    login_page_with_notice(templates, error, previous_username, None)
}

/// Like [`login_page`], but can also show a neutral confirmation banner
/// (currently only the post-logout notice).
pub fn login_page_with_notice(
    templates: &TemplateEngine,
    error: Option<&str>,
    previous_username: Option<&str>,
    notice: Option<&str>,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let mut context = base_admin_context();
    context.insert("page_title".into(), "Staff login — Tapeo".into());
    context.insert("body_class".into(), "page-login".into());
    context.insert("login_error".into(), error.unwrap_or_default().to_string());
    context.insert(
        "login_error_block".into(),
        match error {
            Some(message) => format!("<p class=\"login-error\" role=\"alert\">{}</p>", escape_html(message)),
            None => String::new(),
        },
    );
    context.insert(
        "login_notice_block".into(),
        match notice {
            Some(message) => format!("<p class=\"login-notice\" role=\"status\">{}</p>", escape_html(message)),
            None => String::new(),
        },
    );
    context.insert(
        "previous_username".into(),
        match previous_username {
            Some(username) => escape_html(username),
            None => String::new(),
        },
    );
    Ok(web::text_response(200, templates.render("login", &context)?, "text/html; charset=utf-8"))
}

/// Reads the session token from the request cookies.
pub fn session_token_from(request: &Request) -> Option<String> {
    web::parse_cookies(request)
        .get(crate::session::SESSION_COOKIE)
        .cloned()
}

/// Resolves the authenticated staff user, or an error.
pub fn require_user(
    request: &Request,
    sessions: &SessionStore,
) -> AppResult<StaffUser> {
    let token = session_token_from(request)
        .ok_or_else(|| AppError::Unauthorized("authentication required".into()))?;
    sessions
        .get(&token)
        .map(|entry| entry.user)
        .ok_or_else(|| AppError::Unauthorized("session expired, please log in again".into()))
}

/// Verifies the CSRF token for a mutating admin request.
pub fn require_csrf(
    request: &Request,
    sessions: &SessionStore,
    form: &HashMap<String, String>,
) -> AppResult<()> {
    let token = session_token_from(request)
        .ok_or_else(|| AppError::Unauthorized("authentication required".into()))?;
    let Some(entry) = sessions.get(&token) else {
        return Err(AppError::Unauthorized("session expired".into()));
    };
    let submitted = form.get(CSRF_FIELD).map(String::as_str).unwrap_or_default();
    if submitted.is_empty() || !security::tokens_equal(submitted, &entry.csrf_token) {
        tracing::warn!("CSRF check failed");
        return Err(AppError::Unauthorized("CSRF check failed".into()));
    }
    Ok(())
}

/// Serves the administration landing menu (post-login destination).
pub fn admin_menu(
    templates: &TemplateEngine,
    request: &Request,
    sessions: &SessionStore,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let mut context = base_admin_context();
    context.insert("page_title".into(), "Administration — Tapeo".into());
    context.insert("body_class".into(), "page-admin-menu".into());
    context.insert("username".into(), user.username);
    Ok(web::text_response(200, templates.render("admin-menu", &context)?, "text/html; charset=utf-8"))
}

/// Serves the KPI dashboard.
pub fn dashboard(
    templates: &TemplateEngine,
    request: &Request,
    sessions: &SessionStore,
    repository: &PostgresRepository,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let stats = repository.dashboard_stats()?;

    let mut context = base_admin_context();
    context.insert("page_title".into(), "Dashboard — Tapeo administration".into());
    context.insert("body_class".into(), "page-dashboard".into());
    context.insert("username".into(), user.username);
    context.insert("orders_today".into(), stats.orders_today.to_string());
    context.insert("revenue_today".into(), format!("€{}", stats.revenue_today));
    context.insert("cost_today".into(), format!("€{}", stats.cost_today));
    context.insert("margin_today".into(), format!("€{}", stats.margin_today()));
    context.insert("open_orders".into(), stats.open_orders.to_string());
    Ok(web::text_response(200, templates.render("dashboard", &context)?, "text/html; charset=utf-8"))
}

/// Serves the orders list page.
pub fn orders_page(
    templates: &TemplateEngine,
    request: &Request,
    sessions: &SessionStore,
    repository: &PostgresRepository,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let orders = repository.list_orders()?;

    let csrf_token = session_token_from(request)
        .and_then(|token| sessions.get(&token))
        .map(|entry| entry.csrf_token)
        .unwrap_or_default();

    let rows = orders
        .iter()
        .map(|order| admin_order_row(order, &csrf_token))
        .collect::<Vec<_>>()
        .join("");

    let mut context = base_admin_context();
    context.insert("page_title".into(), "Orders — Tapeo administration".into());
    context.insert("body_class".into(), "page-orders".into());
    context.insert("username".into(), user.username);
    context.insert("orders_rows".into(), if rows.is_empty() {
        "<tr class=\"data-empty-row\"><td colspan=\"7\">No orders yet.</td></tr>".to_string()
    } else {
        rows
    });
    Ok(web::text_response(200, templates.render("orders", &context)?, "text/html; charset=utf-8"))
}

/// Changes an order status (form POST) and returns JSON.
pub fn update_order_status(
    request: &mut Request,
    sessions: &SessionStore,
    repository: &PostgresRepository,
    order_id: i32,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    require_user(request, sessions)?;
    let body = web::read_body(request)
        .map_err(|e| AppError::BadRequest(format!("cannot read body: {}", e)))?;
    let form = web::parse_form(&body);
    require_csrf(request, sessions, &form)?;

    let status = form.get("status").map(String::as_str).unwrap_or_default();
    if !ORDER_STATUSES.contains(&status) {
        return Err(AppError::BadRequest(format!("unknown status '{}'", status)));
    }
    let updated = repository.set_order_status(order_id, status)?;
    if updated {
        Ok(web::json_response(200, &json!({ "ok": true, "order_id": order_id, "status": status })))
    } else {
        Ok(web::json_response(404, &json!({ "error": "order not found" })))
    }
}

/// Serves the cost report page.
pub fn reports_page(
    templates: &TemplateEngine,
    request: &Request,
    sessions: &SessionStore,
    report_service: &ReportService,
    query: &str,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let user = require_user(request, sessions)?;
    let params = web::parse_query(query);
    let from = params.get("from").cloned().unwrap_or_default();
    let to = params.get("to").cloned().unwrap_or_default();

    let (report, error_message) = match report_service.cost_report(&from, &to) {
        Ok(report) => (Some(report), String::new()),
        Err(error) => (None, error.to_string()),
    };

    let mut context = base_admin_context();
    context.insert("page_title".into(), "Cost reports — Tapeo administration".into());
    context.insert("body_class".into(), "page-reports".into());
    context.insert("username".into(), user.username);
    context.insert("from".into(), from);
    context.insert("to".into(), to);
    context.insert("report_error".into(), error_message.clone());
    context.insert(
        "report_error_block".into(),
        if error_message.is_empty() {
            String::new()
        } else {
            format!("<p class=\"login-error\" role=\"alert\">{}</p>", escape_html(&error_message))
        },
    );
    // Escape the serialised report so it survives embedding in a quoted
    // HTML attribute; the browser un-escapes it when reading the dataset.
    let report_json = escape_html(
        &report
            .as_ref()
            .map(|r| serde_json::to_string(r).unwrap_or_else(|_| "{}".to_string()))
            .unwrap_or_else(|| "{}".to_string()),
    );
    let has_report = report.is_some();
    context.insert("report_json".into(), report_json);
    context.insert("has_report".into(), if has_report { "true".to_string() } else { String::new() });
    Ok(web::text_response(200, templates.render("reports", &context)?, "text/html; charset=utf-8"))
}

/// JSON cost report endpoint (also used by the reports page).
pub fn cost_report_json(
    request: &Request,
    sessions: &SessionStore,
    report_service: &ReportService,
    query: &str,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    require_user(request, sessions)?;
    let params = web::parse_query(query);
    let from = params.get("from").cloned().unwrap_or_default();
    let to = params.get("to").cloned().unwrap_or_default();
    let report = report_service.cost_report(&from, &to)?;
    Ok(web::json_response(200, &serde_json::to_value(&report).unwrap_or(json!({}))))
}

/// CSV export of the cost report.
pub fn cost_report_csv(
    request: &Request,
    sessions: &SessionStore,
    report_service: &ReportService,
    query: &str,
) -> AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    require_user(request, sessions)?;
    let params = web::parse_query(query);
    let from = params.get("from").cloned().unwrap_or_default();
    let to = params.get("to").cloned().unwrap_or_default();
    let report = report_service.cost_report(&from, &to)?;

    let mut csv = String::new();
    csv.push_str("section,label,quantity,cost,revenue,margin\n");
    for row in &report.by_day {
        csv.push_str(&csv_row("by_day", row));
    }
    for row in &report.by_product {
        csv.push_str(&csv_row("by_product", row));
    }
    for row in &report.by_category {
        csv.push_str(&csv_row("by_category", row));
    }
    csv.push_str(&format!(
        "totals,,, {}, {}, {}\n",
        report.totals.cost,
        report.totals.revenue,
        report.totals.margin()
    ));

    let mut response = web::text_response(200, csv, "text/csv; charset=utf-8");
    if let Ok(header) = tiny_http::Header::from_bytes(
        &b"Content-Disposition"[..],
        &b"attachment; filename=\"tapeo-cost-report.csv\""[..],
    ) {
        response.add_header(header);
    }
    Ok(response)
}

fn csv_row(section: &str, row: &crate::model::ReportRow) -> String {
    format!(
        "{},{},{},{},{},{}\n",
        section,
        csv_escape(&row.label),
        row.quantity,
        row.cost,
        row.revenue,
        row.margin()
    )
}

/// RFC 4180 escaping for CSV fields.
fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn admin_order_row(order: &AdminOrder, csrf_token: &str) -> String {
    let csrf = format!("<input type=\"hidden\" name=\"_csrf\" value=\"{}\">", escape_html(csrf_token));
    let options = ORDER_STATUSES
        .iter()
        .map(|status| {
            let selected = if *status == order.status { " selected" } else { "" };
            format!("<option value=\"{status}\"{selected}>{status}</option>")
        })
        .collect::<Vec<_>>()
        .join("");
    format!(
        "<tr class=\"data-row\" data-order-id=\"{id}\"><td class=\"data-cell\">{number}</td><td class=\"data-cell\">{customer}</td><td class=\"data-cell\">{phone}</td><td class=\"data-cell\">{pickup}</td><td class=\"data-cell\">{created}</td><td class=\"data-cell\"><span class=\"badge badge-{status_class}\" data-status-badge>{status}</span></td><td class=\"data-cell\"><form class=\"status-form\" data-status-form>{csrf}<label class=\"visually-hidden\" for=\"status-{id}\">Status of order {number}</label><select class=\"status-select\" id=\"status-{id}\" name=\"status\" data-status-select>{options}</select><button class=\"btn btn-sm btn-secondary\" type=\"submit\">Save</button></form></td><td class=\"data-cell\">€{total}</td></tr>",
        id = order.id,
        number = escape_html(&order.order_number),
        customer = escape_html(&order.customer_name),
        phone = escape_html(&order.customer_phone),
        pickup = escape_html(&order.pickup_time),
        created = escape_html(&order.created_at),
        status_class = escape_html(&order.status),
        status = escape_html(&order.status),
        csrf = csrf,
        options = options,
        total = order.total,
    )
}

fn base_admin_context() -> HashMap<String, String> {
    let mut context = HashMap::new();
    context.insert("brand".into(), "Tapeo".into());
    context.insert("year".into(), chrono::Utc::now().format("%Y").to_string());
    context
}