//! Request handlers for the public area: home, menu, checkout,
//! order confirmation and the JSON menu endpoint.

use std::collections::HashMap;

use serde_json::json;
use tiny_http::{Request, Response};

use crate::error::AppError;
use crate::model::OrderSubmission;
use crate::router::RouteContext;
use crate::template::escape_html;
use crate::web;

/// Serves the landing page.
pub fn home(context: &RouteContext, _request: &mut Request, _params: Vec<String>, _query: String) -> crate::AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let mut ctx = base_context();
    ctx.insert("page_title".into(), "Tapeo — Take-away food, ready when you are".into());
    ctx.insert("body_class".into(), "page-home".into());
    ctx.insert("active_nav".into(), "home".into());
    ctx.insert("featured_products".into(), featured_cards(context));
    Ok(web::text_response(200, context.templates.render("home", &ctx)?, "text/html; charset=utf-8"))
}

/// Builds the "Popular dishes" card row from the database (escaped).
fn featured_cards(context: &RouteContext) -> String {
    context
        .order_service
        .featured_products(6)
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(index, product)| {
            let media_class = if index % 2 == 1 {
                "product-media product-media-alt"
            } else {
                "product-media"
            };
            let initial = product
                .name
                .chars()
                .next()
                .map(|c| escape_html(&c.to_string()))
                .unwrap_or_else(|| "?".to_string());
            let price = format!("&euro;{}", product.sale_price);
            format!(
                "<article class=\"product-card\"><div class=\"{media}\" aria-hidden=\"true\">{initial}</div><div class=\"product-body\"><h3 class=\"product-name\">{name}</h3><p class=\"product-description\">{description}</p><div class=\"product-footer\"><span class=\"product-price\">{price}</span><span class=\"badge badge-category\">{category}</span></div></div></article>",
                media = media_class,
                initial = initial,
                name = escape_html(&product.name),
                description = escape_html(&product.description),
                price = price,
                category = escape_html(&product.category_name),
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Serves the menu page shell. Product data arrives via `/api/menu`.
pub fn menu_page(context: &RouteContext, _request: &mut Request, _params: Vec<String>, _query: String) -> crate::AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let mut ctx = base_context();
    ctx.insert("page_title".into(), "Menu — Tapeo".into());
    ctx.insert("body_class".into(), "page-menu".into());
    ctx.insert("active_nav".into(), "menu".into());
    Ok(web::text_response(200, context.templates.render("menu", &ctx)?, "text/html; charset=utf-8"))
}

/// JSON menu grouped by category (consumed by the menu page and cart).
pub fn menu_json(context: &RouteContext, _request: &mut Request, _params: Vec<String>, _query: String) -> crate::AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let menu = context.order_service.menu()?;
    let categories: Vec<serde_json::Value> = menu
        .iter()
        .map(|group| {
            json!({
                "id": group.category.id,
                "name": group.category.name,
                "description": group.category.description,
                "products": group.products.iter().map(|p| json!({
                    "id": p.id,
                    "name": p.name,
                    "description": p.description,
                    "price": p.sale_price.to_string(),
                    "available": p.available,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(web::json_response(200, &json!({ "categories": categories })))
}

/// Creates an order from a JSON body and returns its confirmation.
pub fn create_order(context: &RouteContext, request: &mut Request, _params: Vec<String>, _query: String) -> crate::AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let body = web::read_body(request)
        .map_err(|e| AppError::BadRequest(format!("cannot read request body: {}", e)))?;
    if body.is_empty() {
        return Err(AppError::BadRequest("request body is empty".into()));
    }
    let submission: OrderSubmission = serde_json::from_slice(&body)
        .map_err(|e| AppError::BadRequest(format!("invalid JSON: {}", e)))?;

    let order_number = context.order_service.place_order(&submission)?;
    Ok(web::json_response(201, &json!({ "order_number": order_number })))
}

/// Serves the order confirmation page.
pub fn confirmation(context: &RouteContext, _request: &mut Request, params: Vec<String>, _query: String) -> crate::AppResult<Response<std::io::Cursor<Vec<u8>>>> {
    let order_number = params.first().cloned().unwrap_or_default();
    let order = context
        .order_service
        .confirmed_order(&order_number)?
        .ok_or_else(|| AppError::NotFound("order not found".into()))?;

    let mut ctx = base_context();
    ctx.insert("page_title".into(), format!("Order {} — Tapeo", escape_html(&order.order_number)));
    ctx.insert("body_class".into(), "page-confirmation".into());
    ctx.insert("active_nav".into(), "home".into());
    ctx.insert("order_number".into(), order.order_number.clone());
    ctx.insert("order_customer".into(), escape_html(&order.customer_name));
    ctx.insert("order_phone".into(), escape_html(&order.customer_phone));
    ctx.insert("order_pickup".into(), escape_html(&order.pickup_time));
    ctx.insert("order_notes".into(), if order.notes.is_empty() { "—".to_string() } else { escape_html(&order.notes) });
    ctx.insert("order_total".into(), format!("€{}", order.total));
    ctx.insert(
        "order_items".into(),
        order
            .items
            .iter()
            .map(|item| {
                format!(
                    "<tr class=\"order-item-row\"><td class=\"order-item-name\">{}</td><td class=\"order-item-qty\">{}</td><td class=\"order-item-total\">€{}</td></tr>",
                    escape_html(&item.product_name),
                    item.quantity,
                    item.line_total
                )
            })
            .collect::<Vec<_>>()
            .join(""),
    );
    Ok(web::text_response(200, context.templates.render("confirmation", &ctx)?, "text/html; charset=utf-8"))
}

/// Common template context shared by every public page.
fn base_context() -> HashMap<String, String> {
    let mut context = HashMap::new();
    context.insert("brand".into(), "Tapeo".into());
    context.insert("year".into(), chrono::Utc::now().format("%Y").to_string());
    context
}