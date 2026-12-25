//! 資料のサーバーが受け取る要求と、返す応答。

/// 要求の 1 行目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// `/` で始まる場所。`?` より後ろも含む
    pub target: String,
}

/// 応答。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

pub const OK: u16 = 200;
pub const NOT_FOUND: u16 = 404;
pub const METHOD_NOT_ALLOWED: u16 = 405;
pub const UNAVAILABLE: u16 = 503;

impl Response {
    pub fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Response {
        Response { status, content_type, body: body.into() }
    }

    pub fn html(status: u16, html: String) -> Response {
        Response::new(status, "text/html; charset=utf-8", html)
    }

    pub fn text(status: u16, text: &str) -> Response {
        Response::new(status, "text/plain; charset=utf-8", text)
    }

    /// 見出しだけの応答（HEAD）にする。
    pub fn without_body(self) -> Response {
        Response { body: vec![], ..self }
    }
}
