use crate::error::AppError;
use crate::models::{AuthContext, Role};
use crate::state::AppState;
use crate::util::now_ms;
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamRun {
    pub run_id: String,
    pub exam_version_id: String,
    pub cohort_id: Option<String>,
    pub title: String,
    pub description: Option<String>,

    // Scheduling
    pub scheduled_start_ms: i64,
    pub scheduled_end_ms: i64,
    pub duration_override_ms: Option<i64>,

    // Status
    pub status: RunStatus,
    pub opened_at_ms: Option<i64>,
    pub closed_at_ms: Option<i64>,

    // Settings
    pub allow_late_start: bool,
    pub late_start_grace_ms: i64,
    pub auto_open: bool,
    pub auto_close: bool,

    // Metadata
    pub created_by: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    Scheduled,
    Open,
    Closed,
    Cancelled,
}

impl RunStatus {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "scheduled" => Some(RunStatus::Scheduled),
            "open" => Some(RunStatus::Open),
            "closed" => Some(RunStatus::Closed),
            "cancelled" => Some(RunStatus::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateRunRequest {
    pub exam_version_id: String,
    pub cohort_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub scheduled_start_ms: i64,
    pub scheduled_end_ms: i64,
    pub duration_override_ms: Option<i64>,
    #[serde(default = "default_true")]
    pub allow_late_start: bool,
    #[serde(default = "default_grace_period")]
    pub late_start_grace_ms: i64,
    #[serde(default = "default_true")]
    pub auto_open: bool,
    #[serde(default = "default_true")]
    pub auto_close: bool,
}

fn default_true() -> bool {
    true
}
fn default_grace_period() -> i64 {
    900000
} // 15 minutes

#[derive(Debug, Deserialize)]
pub struct UpdateRunRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub scheduled_start_ms: Option<i64>,
    pub scheduled_end_ms: Option<i64>,
    pub duration_override_ms: Option<i64>,
    pub allow_late_start: Option<bool>,
    pub late_start_grace_ms: Option<i64>,
    pub auto_open: Option<bool>,
    pub auto_close: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ListRunsQuery {
    pub exam_id: Option<String>,
    pub cohort_id: Option<String>,
    pub status: Option<String>,
}

pub fn router() -> axum::Router<AppState> {
    use axum::routing::{delete, get, post, put};
    axum::Router::new()
        // Admin endpoints
        .route("/admin/runs", get(admin_list_runs).post(admin_create_run))
        .route("/admin/runs/:run_id", get(admin_get_run))
        .route("/admin/runs/:run_id", put(admin_update_run))
        .route("/admin/runs/:run_id", delete(admin_delete_run))
        .route("/admin/runs/:run_id/open", post(admin_open_run))
        .route("/admin/runs/:run_id/close", post(admin_close_run))
        .route("/admin/runs/:run_id/cancel", post(admin_cancel_run))
        // Student endpoints
        .route("/student/runs", get(student_list_runs))
        .route("/student/runs/:run_id/join", post(student_join_run))
}

// ============================================================================
// Admin Endpoints
// ============================================================================

pub async fn admin_list_runs(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Query(query): Query<ListRunsQuery>,
) -> Result<Json<Vec<ExamRun>>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    // Build query with proper parameterization
    let mut sql = String::from(
        "SELECT run_id, exam_version_id, cohort_id, title, description, 
                scheduled_start_ms, scheduled_end_ms, duration_override_ms,
                status, opened_at_ms, closed_at_ms,
                allow_late_start, late_start_grace_ms, auto_open, auto_close,
                created_by, created_at_ms, updated_at_ms
         FROM exam_runs WHERE 1=1",
    );

    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    let mut param_idx = 1;

    if let Some(ref exam_id) = query.exam_id {
        sql.push_str(&format!(" AND exam_version_id = ?{}", param_idx));
        params_vec.push(Box::new(exam_id.clone()));
        param_idx += 1;
    }
    if let Some(ref cohort_id) = query.cohort_id {
        sql.push_str(&format!(" AND cohort_id = ?{}", param_idx));
        params_vec.push(Box::new(cohort_id.clone()));
        param_idx += 1;
    }
    if let Some(ref status) = query.status {
        sql.push_str(&format!(" AND status = ?{}", param_idx));
        params_vec.push(Box::new(status.clone()));
    }

    sql.push_str(" ORDER BY scheduled_start_ms DESC");

    let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();

    let mut stmt = conn.prepare(&sql).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    let runs = stmt
        .query_map(params_refs.as_slice(), |row| {
            Ok(ExamRun {
                run_id: row.get(0)?,
                exam_version_id: row.get(1)?,
                cohort_id: row.get(2)?,
                title: row.get(3)?,
                description: row.get(4)?,
                scheduled_start_ms: row.get(5)?,
                scheduled_end_ms: row.get(6)?,
                duration_override_ms: row.get(7)?,
                status: RunStatus::from_str(&row.get::<_, String>(8)?)
                    .unwrap_or(RunStatus::Scheduled),
                opened_at_ms: row.get(9)?,
                closed_at_ms: row.get(10)?,
                allow_late_start: row.get::<_, i64>(11)? != 0,
                late_start_grace_ms: row.get(12)?,
                auto_open: row.get::<_, i64>(13)? != 0,
                auto_close: row.get::<_, i64>(14)? != 0,
                created_by: row.get(15)?,
                created_at_ms: row.get(16)?,
                updated_at_ms: row.get(17)?,
            })
        })
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?;

    let mut result = Vec::new();
    for run in runs {
        result.push(run.map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?);
    }

    Ok(Json(result))
}

pub async fn admin_get_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
) -> Result<Json<ExamRun>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    let run = conn
        .query_row(
            "SELECT run_id, exam_version_id, cohort_id, title, description,
                scheduled_start_ms, scheduled_end_ms, duration_override_ms,
                status, opened_at_ms, closed_at_ms,
                allow_late_start, late_start_grace_ms, auto_open, auto_close,
                created_by, created_at_ms, updated_at_ms
         FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |row| {
                Ok(ExamRun {
                    run_id: row.get(0)?,
                    exam_version_id: row.get(1)?,
                    cohort_id: row.get(2)?,
                    title: row.get(3)?,
                    description: row.get(4)?,
                    scheduled_start_ms: row.get(5)?,
                    scheduled_end_ms: row.get(6)?,
                    duration_override_ms: row.get(7)?,
                    status: RunStatus::from_str(&row.get::<_, String>(8)?)
                        .unwrap_or(RunStatus::Scheduled),
                    opened_at_ms: row.get(9)?,
                    closed_at_ms: row.get(10)?,
                    allow_late_start: row.get::<_, i64>(11)? != 0,
                    late_start_grace_ms: row.get(12)?,
                    auto_open: row.get::<_, i64>(13)? != 0,
                    auto_close: row.get::<_, i64>(14)? != 0,
                    created_by: row.get(15)?,
                    created_at_ms: row.get(16)?,
                    updated_at_ms: row.get(17)?,
                })
            },
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?;

    run.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))
        .map(Json)
}

pub async fn admin_create_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(req): Json<CreateRunRequest>,
) -> Result<Json<ExamRun>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    // Validate
    if req.scheduled_end_ms <= req.scheduled_start_ms {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_schedule",
            "scheduled_end_ms must be after scheduled_start_ms",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    // Verify exam_version exists
    let exam_exists: bool = conn
        .query_row(
            "SELECT 1 FROM exam_versions WHERE exam_version_id = ?1",
            params![req.exam_version_id],
            |_| Ok(true),
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?
        .unwrap_or(false);

    if !exam_exists {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_exam",
            "Exam version not found",
        ));
    }

    // Verify cohort exists if provided
    if let Some(ref cohort_id) = req.cohort_id {
        let cohort_exists: bool = conn
            .query_row(
                "SELECT 1 FROM cohorts WHERE cohort_id = ?1",
                params![cohort_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "db_error",
                    "Database error",
                )
            })?
            .unwrap_or(false);

        if !cohort_exists {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_cohort",
                "Cohort not found",
            ));
        }
    }

    let run_id = format!("run_{}", Uuid::new_v4());
    let now = now_ms();

    conn.execute(
        "INSERT INTO exam_runs (
            run_id, exam_version_id, cohort_id, title, description,
            scheduled_start_ms, scheduled_end_ms, duration_override_ms,
            status, opened_at_ms, closed_at_ms,
            allow_late_start, late_start_grace_ms, auto_open, auto_close,
            created_by, created_at_ms, updated_at_ms,
            started_at_ms, started_by_user_id
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            run_id,
            req.exam_version_id,
            req.cohort_id,
            req.title,
            req.description,
            req.scheduled_start_ms,
            req.scheduled_end_ms,
            req.duration_override_ms,
            "scheduled",
            None::<i64>,
            None::<i64>,
            if req.allow_late_start { 1 } else { 0 },
            req.late_start_grace_ms,
            if req.auto_open { 1 } else { 0 },
            if req.auto_close { 1 } else { 0 },
            ctx.user_id,
            now,
            now,
            // Legacy columns for backward compatibility with migration 013 schema:
            // started_at_ms and started_by_user_id are kept for existing queries
            // but new code should use scheduled_start_ms/created_by
            req.scheduled_start_ms,
            ctx.user_id,
        ]
    ).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to create run")
    })?;

    let run = ExamRun {
        run_id: run_id.clone(),
        exam_version_id: req.exam_version_id,
        cohort_id: req.cohort_id,
        title: req.title,
        description: req.description,
        scheduled_start_ms: req.scheduled_start_ms,
        scheduled_end_ms: req.scheduled_end_ms,
        duration_override_ms: req.duration_override_ms,
        status: RunStatus::Scheduled,
        opened_at_ms: None,
        closed_at_ms: None,
        allow_late_start: req.allow_late_start,
        late_start_grace_ms: req.late_start_grace_ms,
        auto_open: req.auto_open,
        auto_close: req.auto_close,
        created_by: ctx.user_id,
        created_at_ms: now,
        updated_at_ms: now,
    };

    Ok(Json(run))
}

pub async fn admin_update_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
    Json(req): Json<UpdateRunRequest>,
) -> Result<Json<ExamRun>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    // Check run exists and is in SCHEDULED state
    let current_status: String = conn
        .query_row(
            "SELECT status FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))?;

    if current_status != "scheduled" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_state",
            "Can only update runs in SCHEDULED state",
        ));
    }

    let now = now_ms();

    // Update fields individually to avoid dynamic SQL issues
    if let Some(ref title) = req.title {
        conn.execute(
            "UPDATE exam_runs SET title = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![title, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(ref description) = req.description {
        conn.execute(
            "UPDATE exam_runs SET description = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![description, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(start_ms) = req.scheduled_start_ms {
        conn.execute(
            "UPDATE exam_runs SET scheduled_start_ms = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![start_ms, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(end_ms) = req.scheduled_end_ms {
        conn.execute(
            "UPDATE exam_runs SET scheduled_end_ms = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![end_ms, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(duration_ms) = req.duration_override_ms {
        conn.execute(
            "UPDATE exam_runs SET duration_override_ms = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![duration_ms, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(allow_late_start) = req.allow_late_start {
        conn.execute(
            "UPDATE exam_runs SET allow_late_start = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![if allow_late_start { 1i64 } else { 0i64 }, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(grace_ms) = req.late_start_grace_ms {
        conn.execute(
            "UPDATE exam_runs SET late_start_grace_ms = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![grace_ms, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(auto_open) = req.auto_open {
        conn.execute(
            "UPDATE exam_runs SET auto_open = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![if auto_open { 1i64 } else { 0i64 }, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    if let Some(auto_close) = req.auto_close {
        conn.execute(
            "UPDATE exam_runs SET auto_close = ?1, updated_at_ms = ?2 WHERE run_id = ?3",
            params![if auto_close { 1i64 } else { 0i64 }, now, run_id],
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to update run",
            )
        })?;
    }

    // Fetch and return updated run
    admin_get_run(State(state), Extension(ctx), Path(run_id)).await
}

pub async fn admin_delete_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    // Check run exists and is in SCHEDULED state
    let current_status: String = conn
        .query_row(
            "SELECT status FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))?;

    if current_status != "scheduled" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_state",
            "Can only delete runs in SCHEDULED state",
        ));
    }

    // Check for existing attempts
    let attempt_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM attempts WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?;

    if attempt_count > 0 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "has_attempts",
            "Cannot delete run with existing attempts",
        ));
    }

    conn.execute("DELETE FROM exam_runs WHERE run_id = ?1", params![run_id])
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Failed to delete run",
            )
        })?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn admin_open_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
) -> Result<Json<ExamRun>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    let current_status: String = conn
        .query_row(
            "SELECT status FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))?;

    if current_status != "scheduled" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_state",
            "Can only open runs in SCHEDULED state",
        ));
    }

    let now = now_ms();
    conn.execute(
        "UPDATE exam_runs SET status = 'open', opened_at_ms = ?1, updated_at_ms = ?1 WHERE run_id = ?2",
        params![now, run_id]
    ).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to open run")
    })?;

    admin_get_run(State(state), Extension(ctx), Path(run_id)).await
}

pub async fn admin_close_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
) -> Result<Json<ExamRun>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    let current_status: String = conn
        .query_row(
            "SELECT status FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))?;

    if current_status != "open" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_state",
            "Can only close runs in OPEN state",
        ));
    }

    let now = now_ms();
    conn.execute(
        "UPDATE exam_runs SET status = 'closed', closed_at_ms = ?1, updated_at_ms = ?1 WHERE run_id = ?2",
        params![now, run_id]
    ).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to close run")
    })?;

    admin_get_run(State(state), Extension(ctx), Path(run_id)).await
}

pub async fn admin_cancel_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
) -> Result<Json<ExamRun>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    let current_status: String = conn
        .query_row(
            "SELECT status FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))?;

    if current_status == "cancelled" || current_status == "closed" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_state",
            "Cannot cancel a closed or already cancelled run",
        ));
    }

    let now = now_ms();
    conn.execute(
        "UPDATE exam_runs SET status = 'cancelled', updated_at_ms = ?1 WHERE run_id = ?2",
        params![now, run_id],
    )
    .map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Failed to cancel run",
        )
    })?;

    admin_get_run(State(state), Extension(ctx), Path(run_id)).await
}

// ============================================================================
// Student Endpoints
// ============================================================================

pub async fn student_list_runs(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<Vec<ExamRun>>, AppError> {
    if ctx.role != Role::Student {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Student access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    // Get runs that are OPEN and either have no cohort or user is in the cohort
    let mut stmt = conn
        .prepare(
            "SELECT r.run_id, r.exam_version_id, r.cohort_id, r.title, r.description,
                r.scheduled_start_ms, r.scheduled_end_ms, r.duration_override_ms,
                r.status, r.opened_at_ms, r.closed_at_ms,
                r.allow_late_start, r.late_start_grace_ms, r.auto_open, r.auto_close,
                r.created_by, r.created_at_ms, r.updated_at_ms
         FROM exam_runs r
         LEFT JOIN cohort_members cm ON r.cohort_id = cm.cohort_id
         WHERE r.status = 'open' 
           AND (r.cohort_id IS NULL OR cm.user_id = ?1)
         ORDER BY r.scheduled_start_ms DESC",
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?;

    let runs = stmt
        .query_map(params![ctx.user_id], |row| {
            Ok(ExamRun {
                run_id: row.get(0)?,
                exam_version_id: row.get(1)?,
                cohort_id: row.get(2)?,
                title: row.get(3)?,
                description: row.get(4)?,
                scheduled_start_ms: row.get(5)?,
                scheduled_end_ms: row.get(6)?,
                duration_override_ms: row.get(7)?,
                status: RunStatus::from_str(&row.get::<_, String>(8)?)
                    .unwrap_or(RunStatus::Scheduled),
                opened_at_ms: row.get(9)?,
                closed_at_ms: row.get(10)?,
                allow_late_start: row.get::<_, i64>(11)? != 0,
                late_start_grace_ms: row.get(12)?,
                auto_open: row.get::<_, i64>(13)? != 0,
                auto_close: row.get::<_, i64>(14)? != 0,
                created_by: row.get(15)?,
                created_at_ms: row.get(16)?,
                updated_at_ms: row.get(17)?,
            })
        })
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?;

    let mut result = Vec::new();
    for run in runs {
        result.push(run.map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                "Database error",
            )
        })?);
    }

    Ok(Json(result))
}

pub async fn student_join_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(run_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    if ctx.role != Role::Student {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Student access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database error",
        )
    })?;

    // Get run details
    let run: (String, String, Option<String>, Option<i64>, i64, bool, i64) = conn.query_row(
        "SELECT exam_version_id, status, cohort_id, opened_at_ms, scheduled_start_ms, allow_late_start, late_start_grace_ms
         FROM exam_runs WHERE run_id = ?1",
        params![run_id],
        |row| Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get::<_, Option<i64>>(3)?,
            row.get(4)?,
            row.get::<_, i64>(5)? != 0,
            row.get(6)?,
        ))
    ).optional().map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error")
    })?.ok_or_else(|| {
        AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found")
    })?;

    let (
        exam_version_id,
        status,
        cohort_id,
        opened_at_ms,
        _scheduled_start_ms,
        allow_late_start,
        late_start_grace_ms,
    ) = run;

    // Check run is OPEN
    if status != "open" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "run_not_open",
            "Run is not open",
        ));
    }

    // Check cohort membership if cohort is specified
    if let Some(ref cid) = cohort_id {
        let is_member: bool = conn
            .query_row(
                "SELECT 1 FROM cohort_members WHERE cohort_id = ?1 AND user_id = ?2",
                params![cid, ctx.user_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "db_error",
                    "Database error",
                )
            })?
            .unwrap_or(false);

        if !is_member {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "not_in_cohort",
                "You are not a member of this cohort",
            ));
        }
    }

    // Check late start grace period
    if allow_late_start {
        if let Some(opened_ms) = opened_at_ms {
            let now = now_ms();
            let grace_end = opened_ms + late_start_grace_ms;
            if now > grace_end {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "late_start_expired",
                    "Late start grace period has expired",
                ));
            }
        }
    }

    // Check if user already has an attempt for this run
    let existing_attempt: Option<String> = conn.query_row(
        "SELECT attempt_id FROM attempts WHERE exam_version_id = ?1 AND user_id = ?2 AND run_id = ?3",
        params![exam_version_id, ctx.user_id, run_id],
        |row| row.get(0)
    ).optional().map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error")
    })?;

    if let Some(attempt_id) = existing_attempt {
        return Ok(Json(json!({
            "ok": true,
            "attempt_id": attempt_id,
            "message": "Already joined this run"
        })));
    }

    // Create new attempt
    let attempt_id = format!("attempt_{}", Uuid::new_v4());
    let now = now_ms();

    conn.execute(
        "INSERT INTO attempts (
            attempt_id, exam_version_id, user_id, run_id, state, 
            created_at_ms, updated_at_ms
        ) VALUES (?1, ?2, ?3, ?4, 'preopen', ?5, ?6)",
        params![attempt_id, exam_version_id, ctx.user_id, run_id, now, now],
    )
    .map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Failed to create attempt",
        )
    })?;

    Ok(Json(json!({
        "ok": true,
        "attempt_id": attempt_id,
        "exam_version_id": exam_version_id,
        "run_id": run_id
    })))
}

// ============================================================================
// Background Scheduler
// ============================================================================

pub async fn start_run_scheduler(state: AppState) {
    use tracing::{info, warn};
    let mut interval = tokio::time::interval(Duration::from_secs(30));

    loop {
        interval.tick().await;

        let now = now_ms();
        let conn_result = crate::db::conn(&state.db);

        match conn_result {
            Ok(conn) => {
                // Auto-open runs
                match conn.execute(
                    "UPDATE exam_runs 
                     SET status = 'open', opened_at_ms = ?1, updated_at_ms = ?1
                     WHERE status = 'scheduled' 
                       AND auto_open = 1 
                       AND scheduled_start_ms <= ?1",
                    params![now],
                ) {
                    Ok(count) if count > 0 => {
                        info!("Auto-opened {} run(s)", count);
                    }
                    Err(e) => {
                        warn!("Failed to auto-open runs: {}", e);
                    }
                    _ => {}
                }

                // Auto-close runs
                match conn.execute(
                    "UPDATE exam_runs 
                     SET status = 'closed', closed_at_ms = ?1, updated_at_ms = ?1
                     WHERE status = 'open' 
                       AND auto_close = 1 
                       AND scheduled_end_ms <= ?1",
                    params![now],
                ) {
                    Ok(count) if count > 0 => {
                        info!("Auto-closed {} run(s)", count);
                    }
                    Err(e) => {
                        warn!("Failed to auto-close runs: {}", e);
                    }
                    _ => {}
                }
            }
            Err(e) => {
                warn!("Failed to get database connection for scheduler: {}", e);
            }
        }
    }
}
