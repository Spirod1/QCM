use crate::error::AppError;
use crate::models::{AuthContext, OkResponse, Role};
use crate::state::AppState;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::Extension;
use axum::{
    extract::{Path, State},
    Json, Router,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminAlert {
    pub alert_id: String,
    pub attempt_id: String,
    pub alert_type: String,
    pub severity: String,
    pub data: serde_json::Value,
    pub created_at_ms: i64,
    pub acknowledged: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acknowledged_by: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acknowledged_at_ms: Option<i64>,
}

#[derive(Deserialize)]
pub struct AlertRequest {
    pub attempt_id: String,
    pub alert_type: String,
    pub data: serde_json::Value,
}

#[derive(Deserialize)]
pub struct AckRequest {}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/alerts", get(list_alerts))
        .route("/api/alerts", post(receive_alert))
        .route("/admin/alerts/:alert_id/ack", post(acknowledge_alert))
}

async fn receive_alert(
    State(state): State<AppState>,
    Json(body): Json<AlertRequest>,
) -> Result<Json<OkResponse>, AppError> {
    let alert = AdminAlert {
        alert_id: format!("alert_{}", uuid::Uuid::new_v4()),
        attempt_id: body.attempt_id.clone(),
        alert_type: body.alert_type.clone(),
        severity: determine_severity(&body.alert_type),
        data: body.data.clone(),
        created_at_ms: crate::util::now_ms(),
        acknowledged: false,
        acknowledged_by: None,
        acknowledged_at_ms: None,
    };

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    conn.execute(
        "INSERT INTO admin_alerts (alert_id, attempt_id, alert_type, severity, data_json, created_at_ms, acknowledged)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
        params![
            alert.alert_id,
            alert.attempt_id,
            alert.alert_type,
            alert.severity,
            serde_json::to_string(&alert.data).map_err(internal_err)?,
            alert.created_at_ms
        ]
    ).map_err(internal_err)?;

    Ok(Json(OkResponse { ok: true }))
}

async fn list_alerts(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<Vec<AdminAlert>>, AppError> {
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Admin role required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn.prepare(
        "SELECT alert_id, attempt_id, alert_type, severity, data_json, created_at_ms, acknowledged, acknowledged_by, acknowledged_at_ms
         FROM admin_alerts
         ORDER BY created_at_ms DESC
         LIMIT 500"
    ).map_err(internal_err)?;

    let alerts = stmt
        .query_map([], |r: &rusqlite::Row| {
            let data_json: String = r.get(4)?;
            let data = serde_json::from_str(&data_json).unwrap_or(serde_json::Value::Null);
            let acknowledged: i64 = r.get(6)?;

            Ok(AdminAlert {
                alert_id: r.get(0)?,
                attempt_id: r.get(1)?,
                alert_type: r.get(2)?,
                severity: r.get(3)?,
                data,
                created_at_ms: r.get(5)?,
                acknowledged: acknowledged != 0,
                acknowledged_by: r.get(7).ok(),
                acknowledged_at_ms: r.get(8).ok(),
            })
        })
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    Ok(Json(alerts))
}

async fn acknowledge_alert(
    State(state): State<AppState>,
    Path(alert_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
    Json(_body): Json<AckRequest>,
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
        "UPDATE admin_alerts SET acknowledged=1, acknowledged_by=?1, acknowledged_at_ms=?2 WHERE alert_id=?3",
        params![ctx.user_id, crate::util::now_ms(), alert_id]
    ).map_err(internal_err)?;

    Ok(Json(OkResponse { ok: true }))
}

fn determine_severity(alert_type: &str) -> String {
    match alert_type {
        "debugger_detected" | "pause_monitor_removed" => "critical".to_string(),
        "devtools_suspected" | "multi_tab" => "high".to_string(),
        "suspicious_mouse" | "focus_lost" => "medium".to_string(),
        _ => "low".to_string(),
    }
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error",
    )
}
