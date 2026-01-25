// Grade Export and Synchronization
use crate::error::AppError;
use crate::state::AppState;
use crate::models::AuthContext;
use crate::util::now_ms;
use axum::extract::{State, Path, Query, Extension};
use axum::response::Response;
use axum::http::{StatusCode, header};
use axum::Json;
use rusqlite::params;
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

#[derive(Debug, Serialize)]
pub struct GradeRecord {
    pub username: String,
    pub user_id: i64,
    pub attempt_id: String,
    pub score: f64,
    pub max_score: f64,
    pub percentage: f64,
    pub grade: String,
    pub sealed_at_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct GradeExportResponse {
    pub exam_version_id: String,
    pub exam_title: String,
    pub export_format: String,
    pub scale: String,
    pub exported_at_ms: i64,
    pub grade_count: usize,
    pub grades: Vec<GradeRecord>,
}

/// GET /admin/exams/:exam_version_id/grades/export
pub async fn export_grades(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(exam_version_id): Path<String>,
    Query(query): Query<GradeExportQuery>,
) -> Result<Response, AppError> {
    let format = query.format.as_deref().unwrap_or("json");
    let scale = query.scale.as_deref().unwrap_or("french_20");
    
    // Validate format and scale
    if !matches!(format, "json" | "csv" | "xml") {
        return Err(AppError::new(StatusCode::BAD_REQUEST, "invalid_format", "Format must be json, csv, or xml"));
    }
    if !matches!(scale, "french_20" | "letter" | "ects") {
        return Err(AppError::new(StatusCode::BAD_REQUEST, "invalid_scale", "Scale must be french_20, letter, or ects"));
    }
    
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    // Get exam version info
    let exam_title: String = conn
        .query_row(
            "SELECT title FROM exam_versions WHERE exam_version_id = ?1",
            params![exam_version_id],
            |row| row.get(0),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "exam_not_found", "Exam version not found"))?;
    
    // Get all sealed attempts with grades
    let mut stmt = conn.prepare(
        r#"SELECT a.attempt_id, a.user_id, u.username, a.sealed_at_ms,
                  g.score_total_milli, g.score_max_milli, g.percent_x10
           FROM attempts a
           JOIN users u ON u.user_id = a.user_id
           LEFT JOIN attempt_grades g ON g.attempt_id = a.attempt_id 
               AND g.revision_id = (SELECT MAX(revision_id) FROM attempt_grades WHERE attempt_id = a.attempt_id)
           WHERE a.exam_version_id = ?1 AND a.state IN ('SEALED', 'AUTO_SEALED')
           ORDER BY u.username"#
    ).map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Query error: {}", e)))?;
    
    let grades: Vec<GradeRecord> = stmt.query_map(params![exam_version_id], |row| {
        let attempt_id: String = row.get(0)?;
        let user_id: i64 = row.get(1)?;
        let username: String = row.get(2)?;
        let sealed_at_ms: Option<i64> = row.get(3)?;
        let score_milli: Option<i64> = row.get(4)?;
        let max_score_milli: Option<i64> = row.get(5)?;
        let percent_x10: Option<i64> = row.get(6)?;
        
        let (score, max_score, percentage) = if let (Some(s), Some(m), Some(p)) = (score_milli, max_score_milli, percent_x10) {
            (s as f64 / 1000.0, m as f64 / 1000.0, p as f64 / 10.0)
        } else {
            (0.0, 0.0, 0.0)
        };
        
        Ok(GradeRecord {
            username,
            user_id,
            attempt_id,
            score,
            max_score,
            percentage,
            grade: convert_grade(percentage, scale),
            sealed_at_ms,
        })
    }).map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Query error: {}", e)))?
    .collect::<Result<Vec<_>, _>>()
    .map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Row error: {}", e)))?;
    
    let grade_count = grades.len();
    let exported_at_ms = now_ms();
    
    // Log export
    let export_id = format!("export_{}", uuid::Uuid::new_v4());
    let _ = conn.execute(
        "INSERT INTO grade_exports(export_id, exam_version_id, config_id, export_format, scale, grade_count, exported_at_ms, exported_by_user_id, file_path) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![export_id, exam_version_id, None::<String>, format, scale, grade_count as i64, exported_at_ms, ctx.user_id, None::<String>],
    );
    
    // Return response based on format
    match format {
        "json" => {
            let export_response = GradeExportResponse {
                exam_version_id: exam_version_id.clone(),
                exam_title,
                export_format: format.to_string(),
                scale: scale.to_string(),
                exported_at_ms,
                grade_count,
                grades,
            };
            Ok(Json(export_response).into_response())
        }
        "csv" => {
            let mut csv_output = String::new();
            csv_output.push_str("username,user_id,attempt_id,score,max_score,percentage,grade,sealed_at\n");
            for record in &grades {
                csv_output.push_str(&format!(
                    "{},{},{},{},{},{},{},{}\n",
                    record.username,
                    record.user_id,
                    record.attempt_id,
                    record.score,
                    record.max_score,
                    record.percentage,
                    record.grade,
                    record.sealed_at_ms.unwrap_or(0)
                ));
            }
            
            Ok(Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/csv")
                .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"grades_{}.csv\"", exam_version_id))
                .body(axum::body::Body::from(csv_output))
                .unwrap())
        }
        "xml" => {
            let mut xml_output = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<grades>\n");
            for record in &grades {
                xml_output.push_str(&format!(
                    "  <grade>\n    <username>{}</username>\n    <user_id>{}</user_id>\n    <attempt_id>{}</attempt_id>\n    <score>{}</score>\n    <max_score>{}</max_score>\n    <percentage>{}</percentage>\n    <grade>{}</grade>\n    <sealed_at>{}</sealed_at>\n  </grade>\n",
                    record.username,
                    record.user_id,
                    record.attempt_id,
                    record.score,
                    record.max_score,
                    record.percentage,
                    record.grade,
                    record.sealed_at_ms.unwrap_or(0)
                ));
            }
            xml_output.push_str("</grades>");
            
            Ok(Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "application/xml")
                .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"grades_{}.xml\"", exam_version_id))
                .body(axum::body::Body::from(xml_output))
                .unwrap())
        }
        _ => Err(AppError::new(StatusCode::BAD_REQUEST, "invalid_format", "Invalid format")),
    }
}

/// Convert percentage to grade based on scale
fn convert_grade(percentage: f64, scale: &str) -> String {
    match scale {
        "french_20" => {
            // Convert percentage to /20 scale
            let grade_20 = (percentage / 100.0) * 20.0;
            format!("{:.2}/20", grade_20)
        }
        "letter" => {
            // US letter grades
            if percentage >= 90.0 {
                "A".to_string()
            } else if percentage >= 80.0 {
                "B".to_string()
            } else if percentage >= 70.0 {
                "C".to_string()
            } else if percentage >= 60.0 {
                "D".to_string()
            } else {
                "F".to_string()
            }
        }
        "ects" => {
            // ECTS grades
            if percentage >= 90.0 {
                "A".to_string()
            } else if percentage >= 80.0 {
                "B".to_string()
            } else if percentage >= 70.0 {
                "C".to_string()
            } else if percentage >= 60.0 {
                "D".to_string()
            } else if percentage >= 50.0 {
                "E".to_string()
            } else if percentage >= 40.0 {
                "FX".to_string()
            } else {
                "F".to_string()
            }
        }
        _ => format!("{}%", percentage),
    }
}

/// POST /admin/exams/:exam_version_id/grades/push
pub async fn push_grades(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_exam_version_id): Path<String>,
    Json(_body): Json<GradePushRequest>,
) -> Result<Response, AppError> {
    // TODO: Implement grade push to external systems
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "Grade push not yet implemented"))
}

pub fn router() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    
    axum::Router::new()
        .route("/admin/exams/:exam_version_id/grades/export", get(export_grades))
        .route("/admin/exams/:exam_version_id/grades/push", post(push_grades))
}
