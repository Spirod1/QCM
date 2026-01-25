// Grade Export and Synchronization
use crate::error::AppError;
use crate::state::AppState;
use crate::models::AuthContext;
use axum::extract::{State, Path, Query, Extension};
use axum::response::Response;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct GradeExportQuery {
    format: Option<String>,  // json, csv, xml
    scale: Option<String>,   // french_20, letter, ects
}

#[derive(Debug, Deserialize)]
pub struct GradePushRequest {
    config_id: String,
}

/// GET /admin/exams/:exam_version_id/grades/export
pub async fn export_grades(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_exam_version_id): Path<String>,
    Query(_query): Query<GradeExportQuery>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "Grade export not yet implemented"))
}

/// POST /admin/exams/:exam_version_id/grades/push
pub async fn push_grades(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_exam_version_id): Path<String>,
    Json(_body): Json<GradePushRequest>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "Grade push not yet implemented"))
}

pub fn router() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    
    axum::Router::new()
        .route("/admin/exams/:exam_version_id/grades/export", get(export_grades))
        .route("/admin/exams/:exam_version_id/grades/push", post(push_grades))
}
