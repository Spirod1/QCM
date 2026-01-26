use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug)]
pub struct AppError {
    pub http: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub details: Option<Value>,
    pub retry_after_ms: Option<u64>,
}

impl AppError {
    pub fn new(http: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            http,
            code,
            message: message.into(),
            details: None,
            retry_after_ms: None,
        }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn with_retry_after_ms(mut self, ms: u64) -> Self {
        self.retry_after_ms = Some(ms);
        self
    }
}

#[derive(Serialize)]
pub struct ErrorEnvelope {
    pub error: ApiError,
}

#[derive(Serialize)]
pub struct ApiError {
    pub code: String,
    pub http: u16,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // request_id injected by middleware; if missing, emit a fallback
        let request_id = crate::middleware::request_id::get_current_request_id()
            .unwrap_or_else(|| "req_unknown".to_string());

        let env = ErrorEnvelope {
            error: ApiError {
                code: self.code.to_string(),
                http: self.http.as_u16(),
                message: self.message,
                details: self.details,
                request_id,
                retry_after_ms: self.retry_after_ms,
            },
        };

        let mut resp = (self.http, Json(env)).into_response();
        if let Some(ms) = self.retry_after_ms {
            let secs = ((ms + 999) / 1000).max(1);
            resp.headers_mut().insert(
                axum::http::header::RETRY_AFTER,
                axum::http::HeaderValue::from_str(&secs.to_string())
                    .unwrap_or_else(|_| axum::http::HeaderValue::from_static("1")),
            );
        }
        resp
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(_: rusqlite::Error) -> Self {
        // Never leak DB internals to clients.
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error.",
        )
    }
}
