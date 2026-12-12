//! Static file serving.
//!
//! Serves CSS, JavaScript, and image files from the static directory.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use tiny_http::{Header, Response};

/// MIME type mapping for common file extensions.
fn mime_for_extension(path: &Path) -> &'static str {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            match ext.to_lowercase().as_str() {
                "css" => "text/css",
                "js" => "application/javascript",
                "html" | "htm" => "text/html",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "svg" => "image/svg+xml",
                "ico" => "image/x-icon",
                "json" => "application/json",
                "txt" => "text/plain",
                _ => "application/octet-stream",
            }
        })
        .unwrap_or("application/octet-stream")
}

/// Serve a static file.
pub fn serve_static(
    path: &str,
    _app_state: &crate::context::AppState,
) -> Response<Cursor<Vec<u8>>> {
    // Remove the /static/ prefix
    let file_path = path.strip_prefix("/static/").unwrap_or(path);
    
    // Construct the full path
    let static_dir = std::env::current_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join("static");
    
    let full_path = static_dir.join(file_path);
    
    // Check if file exists
    if !full_path.exists() {
        return html_response(404, "Not Found", "Static file not found");
    }
    
    // Security: prevent directory traversal
    if full_path.starts_with(&static_dir) {
        match fs::read(&full_path) {
            Ok(bytes) => {
                let mime_type = mime_for_extension(&full_path);
                
                Response::new(
                    tiny_http::StatusCode(200),
                    vec![Header::from_bytes(
                        &b"Content-Type"[..],
                        mime_type.as_bytes(),
                    ).unwrap()],
                    Cursor::new(bytes),
                    None,
                    None,
                )
            }
            Err(_) => html_response(500, "Error", "Failed to read file"),
        }
    } else {
        html_response(403, "Forbidden", "Access denied")
    }
}

fn html_response(status: u16, title: &str, body: &str) -> Response<Cursor<Vec<u8>>> {
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>{}</title>
</head>
<body>
    <h1>{}</h1>
    <p>{}</p>
</body>
</html>"#,
        title, title, body
    );

    Response::new(
        tiny_http::StatusCode(status),
        vec![Header::from_bytes(
            &b"Content-Type"[..],
            b"text/html; charset=utf-8",
        ).unwrap()],
        Cursor::new(html.clone().into_bytes()),
        Some(html.len()),
        None,
    )
}
