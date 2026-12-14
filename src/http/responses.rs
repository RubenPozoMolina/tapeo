//! Response builders

use tiny_http::{Response, Header, StatusCode};
use std::io::Cursor;
use serde::Serialize;

use crate::error::AppError;

/// Builder for HTML responses
pub struct ResponseBuilder {
    status: StatusCode,
    content_type: &'static str,
    body: Vec<u8>,
    headers: Vec<Header>,
}

impl ResponseBuilder {
    pub fn new() -> Self {
        Self {
            status: StatusCode(200),
            content_type: "text/html; charset=utf-8",
            body: Vec::new(),
            headers: Vec::new(),
        }
    }

    pub fn status(mut self, code: u16) -> Self {
        self.status = StatusCode(code);
        self
    }

    pub fn content_type(mut self, ct: &'static str) -> Self {
        self.content_type = ct;
        self
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        if let Ok(header) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            self.headers.push(header);
        }
        self
    }

    pub fn build(self) -> Response<Cursor<Vec<u8>>> {
        let mut headers = self.headers;
        let content_length = self.body.len();
        headers.push(Header::from_bytes(b"Content-Type", self.content_type.as_bytes()).unwrap());
        headers.push(Header::from_bytes(b"Content-Length", content_length.to_string().as_bytes()).unwrap());

        Response::new(
            self.status,
            headers,
            Cursor::new(self.body),
            Some(content_length),
            None,
        )
    }

    pub fn redirect(url: &str) -> Response<Cursor<Vec<u8>>> {
        Response::new(
            StatusCode(303),
            vec![Header::from_bytes(b"Location", url.as_bytes()).unwrap()],
            Cursor::new(vec![]),
            Some(0),
            None,
        )
    }

    pub fn error(error: &AppError) -> Response<Cursor<Vec<u8>>> {
        let code = error.status_code();
        let msg = error.to_string();

        let body = format!(
            r#"<!DOCTYPE html><html><head><title>{}</title></head>
<body style="font-family:sans-serif;text-align:center;padding:50px;">
<h1>{}</h1><p>{}</p><a href="/">Go back</a>
</body></html>"#,
            code, code, msg
        );
        let body_bytes = body.into_bytes();
        let body_len = body_bytes.len();

        let mut headers = vec![
            Header::from_bytes(b"Content-Type", b"text/html; charset=utf-8").unwrap(),
        ];
        headers.push(Header::from_bytes(b"Content-Length", body_len.to_string().as_bytes()).unwrap());

        Response::new(
            StatusCode(code),
            headers,
            Cursor::new(body_bytes),
            Some(body_len),
            None,
        )
    }
}

impl Default for ResponseBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for JSON responses
pub struct JsonBuilder {
    body: Vec<u8>,
    status: StatusCode,
}

impl JsonBuilder {
    pub fn new<T: Serialize>(data: &T) -> Self {
        let body = serde_json::to_vec(data).unwrap_or_else(|_| b"{\"error\":\"Internal error\"}".to_vec());
        Self { body, status: StatusCode(200) }
    }

    pub fn status(mut self, code: u16) -> Self {
        self.status = StatusCode(code);
        self
    }

    pub fn build(self) -> Response<Cursor<Vec<u8>>> {
        let content_length = self.body.len();
        let headers = vec![
            Header::from_bytes(b"Content-Type", b"application/json; charset=utf-8").unwrap(),
            Header::from_bytes(b"Content-Length", content_length.to_string().as_bytes()).unwrap(),
        ];

        Response::new(
            self.status,
            headers,
            Cursor::new(self.body),
            Some(content_length),
            None,
        )
    }

    pub fn error(error: &AppError) -> Response<Cursor<Vec<u8>>> {
        let code = error.status_code();
        let msg = error.to_string();
        let body = format!(r#"{{"error":"{}","code":{}}}"#, msg, code);
        let body_bytes = body.into_bytes();
        let body_len = body_bytes.len();

        let headers = vec![
            Header::from_bytes(b"Content-Type", b"application/json; charset=utf-8").unwrap(),
            Header::from_bytes(b"Content-Length", body_len.to_string().as_bytes()).unwrap(),
        ];

        Response::new(
            StatusCode(code),
            headers,
            Cursor::new(body_bytes),
            Some(body_len),
            None,
        )
    }
}
