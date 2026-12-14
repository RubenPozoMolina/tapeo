//! HTTP server implementation using tiny_http

use tiny_http::{Server, Request, Method};
use tokio::runtime::Runtime;
use tracing::info;

use super::router::Route;
use super::handlers::{self, HandlerState};

pub struct HttpServer {
    server: Server,
    runtime: Runtime,
    state: std::sync::Arc<HandlerState>,
}

impl HttpServer {
    pub fn new(listen_addr: &str, state: HandlerState) -> Result<Self, Box<dyn std::error::Error>> {
        let server = Server::http(listen_addr)?;
        let runtime = Runtime::new()?;

        info!(addr = listen_addr, "HTTP server initialized");

        Ok(Self {
            server,
            runtime,
            state: std::sync::Arc::new(state),
        })
    }

    pub fn run(self) -> ! {
        info!("Starting request handling");

        for request in self.server.incoming_requests() {
            self.handle_request(request);
        }

        unreachable!()
    }

    fn handle_request(&self, mut request: Request) {
        let state = self.state.clone();
        let url = request.url().to_string();
        let method = request.method().clone();

        // Read body for POST requests
        let mut body = Vec::new();
        if *request.method() == Method::Post {
            let _ = request.as_reader().read_to_end(&mut body);
        }

        // Run async handler synchronously and respond
        let response = self.runtime.block_on(async move {
            handle_request_async(&state, url, method, &body).await
        });

        let _ = request.respond(response);
    }
}

async fn handle_request_async(
    state: &HandlerState,
    url: String,
    method: Method,
    body: &[u8],
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let route = Route::parse(&url, &method);

    match route {
        Route::Index | Route::Menu => {
            handlers::handle_menu(state, None, &url).await
        }
        Route::Cart => {
            handlers::handle_cart(state, None, &url).await
        }
        Route::SubmitOrder => {
            handlers::handle_submit_order(state, body).await
        }
        Route::Confirmation(_) => {
            super::responses::ResponseBuilder::redirect("/cart")
        }

        Route::ApiHealth => {
            handlers::handle_health()
        }
        Route::ApiProducts => {
            handlers::handle_api_products(state, None, &url).await
        }
        Route::ApiCart => {
            handlers::handle_api_cart(state, None, &url).await
        }

        Route::AdminLogin => {
            if method == Method::Post {
                handlers::handle_login_submit(state, body).await
            } else {
                handlers::handle_login(state, None, &url).await
            }
        }
        Route::AdminLogout => {
            handlers::handle_logout(state, None, &url).await
        }
        Route::AdminDashboard => {
            handlers::handle_dashboard(state, None, &url).await
        }
        Route::AdminOrders => {
            handlers::handle_orders(state, None, &url).await
        }
        Route::AdminReports => {
            handlers::handle_reports(state, None, &url).await
        }
        Route::AdminCsvExport => {
            handlers::handle_csv_export(state, None, &url).await
        }
        Route::AdminUpdateStatus => {
            handlers::handle_update_status(state, body, None, &url).await
        }

        Route::Static(path) => {
            handlers::handle_static(state, &path).await
        }

        Route::NotFound => {
            super::responses::ResponseBuilder::error(&crate::error::AppError::NotFound)
        }
    }
}
