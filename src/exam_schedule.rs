#![allow(dead_code)]

use crate::error::AppError;
use crate::models::{AuthContext, OkResponse, Role};
use crate::state::AppState;
use crate::util::now_ms;
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::Extension;
use axum::{
    extract::{Path, State},
    Json, Router,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSchedule {
    pub schedule_id: String,
    pub exam_version_id: String,
    pub start_datetime_ms: i64,
    pub end_datetime_ms: i64,
    pub duration_ms: i64,
    pub lobby_minutes: i32,
    pub late_join_minutes: i32,
    pub created_by: i64,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum ExamPhase {
    NotYet,
    Lobby,
    Running,
    LateJoinAllowed,
    LateJoinClosed,
    Ended,
}

impl ExamSchedule {
    pub fn get_phase(&self, now_ms: i64) -> ExamPhase {
        let lobby_start = self.start_datetime_ms - (self.lobby_minutes as i64 * 60_000);
        let late_join_end = self.start_datetime_ms + (self.late_join_minutes as i64 * 60_000);

        if now_ms < lobby_start {
            return ExamPhase::NotYet;
        }
        if now_ms < self.start_datetime_ms {
            return ExamPhase::Lobby;
        }

        // If late joins are allowed (late_join_minutes > 0) and we're in the late join window
        if self.late_join_minutes > 0 && now_ms < late_join_end {
            return ExamPhase::LateJoinAllowed;
        }

        // If we're past late join period (or no late joins allowed) but before exam end
        if now_ms < self.end_datetime_ms {
            // If late joins were never allowed, it's just Running
            if self.late_join_minutes == 0 {
                return ExamPhase::Running;
            }
            // Otherwise, late joins are now closed
            return ExamPhase::LateJoinClosed;
        }

        ExamPhase::Ended
    }

    pub fn remaining_for_student(&self, join_time_ms: i64, now_ms: i64) -> i64 {
        let student_end = std::cmp::min(join_time_ms + self.duration_ms, self.end_datetime_ms);
        (student_end - now_ms).max(0)
    }
}

#[derive(Deserialize)]
pub struct CreateScheduleRequest {
    pub start_datetime_ms: i64,
    pub end_datetime_ms: i64,
    pub duration_ms: i64,
    pub lobby_minutes: Option<i32>,
    pub late_join_minutes: Option<i32>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/exam/:exam_id/schedules", get(list_schedules))
        .route("/admin/exam/:exam_id/schedules", post(create_schedule))
        .route(
            "/admin/exam/:exam_id/schedules/:schedule_id",
            put(update_schedule),
        )
        .route(
            "/admin/exam/:exam_id/schedules/:schedule_id",
            delete(delete_schedule),
        )
        .route("/exam/:exam_id/lobby", get(get_lobby_status))
}

async fn create_schedule(
    State(state): State<AppState>,
    Path(exam_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<CreateScheduleRequest>,
) -> Result<Json<ExamSchedule>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin role required",
        ));
    }

    let schedule = ExamSchedule {
        schedule_id: format!("sched_{}", uuid::Uuid::new_v4()),
        exam_version_id: exam_id,
        start_datetime_ms: body.start_datetime_ms,
        end_datetime_ms: body.end_datetime_ms,
        duration_ms: body.duration_ms,
        lobby_minutes: body.lobby_minutes.unwrap_or(10),
        late_join_minutes: body.late_join_minutes.unwrap_or(15),
        created_by: ctx.user_id,
        created_at_ms: now_ms(),
    };

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    conn.execute(
        "INSERT INTO exam_schedules (schedule_id, exam_version_id, start_datetime_ms, end_datetime_ms, duration_ms, lobby_minutes, late_join_minutes, created_by, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            schedule.schedule_id,
            schedule.exam_version_id,
            schedule.start_datetime_ms,
            schedule.end_datetime_ms,
            schedule.duration_ms,
            schedule.lobby_minutes,
            schedule.late_join_minutes,
            schedule.created_by,
            schedule.created_at_ms
        ]
    ).map_err(internal_err)?;

    Ok(Json(schedule))
}

async fn list_schedules(
    State(state): State<AppState>,
    Path(exam_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<Vec<ExamSchedule>>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin role required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn.prepare(
        "SELECT schedule_id, exam_version_id, start_datetime_ms, end_datetime_ms, duration_ms, lobby_minutes, late_join_minutes, created_by, created_at_ms
         FROM exam_schedules WHERE exam_version_id = ? ORDER BY start_datetime_ms ASC"
    ).map_err(internal_err)?;

    let schedules = stmt
        .query_map([&exam_id], |r| {
            Ok(ExamSchedule {
                schedule_id: r.get(0)?,
                exam_version_id: r.get(1)?,
                start_datetime_ms: r.get(2)?,
                end_datetime_ms: r.get(3)?,
                duration_ms: r.get(4)?,
                lobby_minutes: r.get(5)?,
                late_join_minutes: r.get(6)?,
                created_by: r.get(7)?,
                created_at_ms: r.get(8)?,
            })
        })
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    Ok(Json(schedules))
}

async fn update_schedule(
    State(state): State<AppState>,
    Path((exam_id, schedule_id)): Path<(String, String)>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<CreateScheduleRequest>,
) -> Result<Json<ExamSchedule>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin role required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    conn.execute(
        "UPDATE exam_schedules SET start_datetime_ms=?1, end_datetime_ms=?2, duration_ms=?3, lobby_minutes=?4, late_join_minutes=?5
         WHERE schedule_id=?6 AND exam_version_id=?7",
        params![
            body.start_datetime_ms,
            body.end_datetime_ms,
            body.duration_ms,
            body.lobby_minutes.unwrap_or(10),
            body.late_join_minutes.unwrap_or(15),
            schedule_id,
            exam_id
        ]
    ).map_err(internal_err)?;

    // Fetch and return updated schedule
    let schedule: ExamSchedule = conn.query_row(
        "SELECT schedule_id, exam_version_id, start_datetime_ms, end_datetime_ms, duration_ms, lobby_minutes, late_join_minutes, created_by, created_at_ms
         FROM exam_schedules WHERE schedule_id = ?",
        [&schedule_id],
        |r| Ok(ExamSchedule {
            schedule_id: r.get(0)?,
            exam_version_id: r.get(1)?,
            start_datetime_ms: r.get(2)?,
            end_datetime_ms: r.get(3)?,
            duration_ms: r.get(4)?,
            lobby_minutes: r.get(5)?,
            late_join_minutes: r.get(6)?,
            created_by: r.get(7)?,
            created_at_ms: r.get(8)?,
        })
    ).map_err(internal_err)?;

    Ok(Json(schedule))
}

async fn delete_schedule(
    State(state): State<AppState>,
    Path((exam_id, schedule_id)): Path<(String, String)>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<OkResponse>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin role required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    conn.execute(
        "DELETE FROM exam_schedules WHERE schedule_id=? AND exam_version_id=?",
        params![schedule_id, exam_id],
    )
    .map_err(internal_err)?;

    Ok(Json(OkResponse { ok: true }))
}

#[derive(Serialize)]
pub struct LobbyStatus {
    pub phase: ExamPhase,
    pub lobby_count: i32,
    pub start_datetime_ms: i64,
    pub remaining_ms: i64,
}

async fn get_lobby_status(
    State(state): State<AppState>,
    Path(exam_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<LobbyStatus>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Get active schedule for this exam
    let schedule: Option<ExamSchedule> = conn.query_row(
        "SELECT schedule_id, exam_version_id, start_datetime_ms, end_datetime_ms, duration_ms, lobby_minutes, late_join_minutes, created_by, created_at_ms
         FROM exam_schedules WHERE exam_version_id = ? AND end_datetime_ms > ? ORDER BY start_datetime_ms ASC LIMIT 1",
        params![&exam_id, now_ms()],
        |r| Ok(ExamSchedule {
            schedule_id: r.get(0)?,
            exam_version_id: r.get(1)?,
            start_datetime_ms: r.get(2)?,
            end_datetime_ms: r.get(3)?,
            duration_ms: r.get(4)?,
            lobby_minutes: r.get(5)?,
            late_join_minutes: r.get(6)?,
            created_by: r.get(7)?,
            created_at_ms: r.get(8)?,
        })
    ).optional().map_err(internal_err)?;

    let current_time = now_ms();

    if let Some(sched) = schedule {
        let phase = sched.get_phase(current_time);
        let lobby_count: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM attempts WHERE exam_version_id = ? AND state = 'LOBBY'",
                [&exam_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        Ok(Json(LobbyStatus {
            phase,
            lobby_count,
            start_datetime_ms: sched.start_datetime_ms,
            remaining_ms: (sched.start_datetime_ms - current_time).max(0),
        }))
    } else {
        Ok(Json(LobbyStatus {
            phase: ExamPhase::NotYet,
            lobby_count: 0,
            start_datetime_ms: 0,
            remaining_ms: 0,
        }))
    }
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
}
