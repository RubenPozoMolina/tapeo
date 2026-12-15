//! Application entry point and server setup.

use std::error::Error;
use std::fs;
use tiny_http::{Server, Response, Header};

use crate::config::Config;
use crate::db::DbPool;
use crate::handlers::Handlers;
use std::io::Cursor;

pub fn run(config: Config) -> Result<(), Box<dyn Error + Send + Sync>> {
    let pool = DbPool::new(&config.database_url)?;
    let handlers = Handlers::new(pool);
    
    let server = Server::http(format!("{}:{}", config.host, config.port))?;
    
    println!("Tapeo server running on http://{}:{}", config.host, config.port);
    println!("Static files from: {}", config.static_path);

    for mut request in server.incoming_requests() {
        let url = request.url().to_string();
        let response = match url.as_str() {
            "/health" => handlers.health(&request)?,
            "/api/menu" => handlers.menu(&request)?,
            "/api/orders" => handlers.order(&mut request)?,
            "/" => handlers.home(&request)?,
            "/menu" => handlers.menu_page(&request)?,
            "/cart" => handlers.home(&request)?, // Placeholder for cart page
            "/admin/login" => handlers.admin_login(&request)?,
            "/admin/dashboard" => handlers.dashboard(&request)?,
            "/admin/orders" => handlers.dashboard(&request)?, // Placeholder for orders
            "/admin/reports" => handlers.dashboard(&request)?, // Placeholder for reports
            _ => {
                // Check if it's a static file
                if url.starts_with("/static/") {
                    serve_static_file(&url, &config.static_path)?
                } else {
                    use serde_json::json;
                    Response::from_data(
                        serde_json::to_vec(&json!({"error": "not found"})).unwrap()
                    ).with_status_code(404)
                }
            },
        };
        
        let _ = request.respond(response);
    }

    Ok(())
}

fn serve_static_file(url: &str, static_path: &str) -> Result<Response<Cursor<Vec<u8>>>, Box<dyn Error + Send + Sync>> {
    let path = url.strip_prefix("/static/").unwrap_or(url);
    let full_path = format!("{}/{}", static_path, path);
    
    match fs::read(&full_path) {
        Ok(content) => {
            let content_type = get_content_type(path);
            let mut response = Response::from_data(content);
            
            if let Ok(header) = Header::from_bytes(b"Content-Type", content_type) {
                response.add_header(header);
            }
            
            Ok(response)
        }
        Err(_) => {
            Ok(Response::from_string("Not found").with_status_code(404))
        }
    }
}

fn get_content_type(path: &str) -> &'static [u8] {
    if path.ends_with(".css") {
        b"text/css"
    } else if path.ends_with(".js") {
        b"application/javascript"
    } else if path.ends_with(".html") {
        b"text/html"
    } else if path.ends_with(".png") {
        b"image/png"
    } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        b"image/jpeg"
    } else if path.ends_with(".gif") {
        b"image/gif"
    } else if path.ends_with(".svg") {
        b"image/svg+xml"
    } else {
        b"text/plain"
    }
}
