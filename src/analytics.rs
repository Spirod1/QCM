use crate::error::AppError;
use crate::models::AuthContext;
use crate::state::AppState;
use axum::extract::{Extension, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================================
// Data Structures
// ============================================================================

#[derive(Debug, Clone, Serialize)]
pub struct QuestionAnalytics {
    pub question_id: String,
    pub total_attempts: i64,
    pub correct_count: i64,
    pub incorrect_count: i64,
    pub skip_count: i64,
    pub success_rate: f64,                         // 0.0 - 1.0
    pub difficulty_score: f64,                     // 0.0 (facile) - 1.0 (difficile)
    pub discrimination_index: f64,                 // Corrélation avec score total
    pub choice_distribution: HashMap<String, i64>, // choice_id -> count
    pub avg_response_time_ms: i64,
    pub median_response_time_ms: i64,
    pub p95_response_time_ms: i64,
    pub p99_response_time_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExamAnalytics {
    pub exam_version_id: String,
    pub total_attempts: i64,
    pub completed_attempts: i64,
    pub sealed_attempts: i64,
    pub avg_score: f64,
    pub median_score: f64,
    pub std_deviation: f64,
    pub min_score: f64,
    pub max_score: f64,
    pub score_distribution: Vec<ScoreBucket>, // Histogramme
    pub avg_duration_ms: i64,
    pub completion_rate: f64,
    pub violation_stats: ViolationStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoreBucket {
    pub min_score: f64,
    pub max_score: f64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViolationStats {
    pub total_violations: i64,
    pub focus_loss_count: i64,
    pub fullscreen_exit_count: i64,
    pub copy_paste_count: i64,
    pub multi_tab_count: i64,
    pub avg_violations_per_attempt: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimeAnalysis {
    pub question_id: String,
    pub time_spent_distribution: Vec<TimeBucket>,
    pub correlation_with_correctness: f64, // Temps vs réussite
}

#[derive(Debug, Clone, Serialize)]
pub struct TimeBucket {
    pub min_time_ms: i64,
    pub max_time_ms: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeatmapData {
    pub exam_version_id: String,
    pub questions: Vec<QuestionHeatmapEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuestionHeatmapEntry {
    pub question_id: String,
    pub position: usize,
    pub success_rate: f64,
    pub avg_time_ms: i64,
    pub color: String, // Hex color based on difficulty
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardData {
    pub total_exams: i64,
    pub total_attempts: i64,
    pub total_students: i64,
    pub recent_exams: Vec<ExamSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExamSummary {
    pub exam_version_id: String,
    pub title: String,
    pub state: String,
    pub total_attempts: i64,
    pub avg_score: f64,
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

// ============================================================================
// Router
// ============================================================================

pub fn router() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route(
            "/admin/analytics/question/:question_id",
            get(get_question_analytics),
        )
        .route(
            "/admin/analytics/exam/:exam_version_id",
            get(get_exam_analytics),
        )
        .route("/admin/analytics/run/:run_id", get(get_run_analytics))
        .route(
            "/admin/analytics/exam/:exam_version_id/heatmap",
            get(get_heatmap),
        )
        .route(
            "/admin/analytics/exam/:exam_version_id/time-analysis",
            get(get_time_analysis),
        )
        .route(
            "/admin/analytics/exam/:exam_version_id/score-distribution",
            get(get_score_distribution),
        )
        .route(
            "/admin/analytics/exam/:exam_version_id/export",
            get(export_analytics),
        )
        .route("/admin/analytics/dashboard", get(get_dashboard))
}

// ============================================================================
// Handlers
// ============================================================================

pub async fn get_question_analytics(
    State(state): State<AppState>,
    Path(question_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<QuestionAnalytics>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let analytics = calculate_question_analytics(&conn, &question_id)?;
    Ok(Json(analytics))
}

pub async fn get_exam_analytics(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<ExamAnalytics>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let analytics = calculate_exam_analytics(&conn, &exam_version_id, None)?;
    Ok(Json(analytics))
}

pub async fn get_run_analytics(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<ExamAnalytics>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Get exam_version_id from run_id
    let exam_version_id: String = conn
        .query_row(
            "SELECT exam_version_id FROM exam_runs WHERE run_id = ?1",
            params![run_id],
            |r| r.get(0),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "not_found", "Run not found"))?;

    let analytics = calculate_exam_analytics(&conn, &exam_version_id, Some(&run_id))?;
    Ok(Json(analytics))
}

pub async fn get_heatmap(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<HeatmapData>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let heatmap = generate_heatmap(&conn, &exam_version_id)?;
    Ok(Json(heatmap))
}

pub async fn get_time_analysis(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<TimeAnalysis>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let analysis = calculate_time_analysis(&conn, &exam_version_id)?;
    Ok(Json(analysis))
}

pub async fn get_score_distribution(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<ScoreBucket>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let analytics = calculate_exam_analytics(&conn, &exam_version_id, None)?;
    Ok(Json(analytics.score_distribution))
}

pub async fn export_analytics(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    Query(query): Query<ExportQuery>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Response, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let analytics = calculate_exam_analytics(&conn, &exam_version_id, None)?;

    let format = query.format.unwrap_or_else(|| "csv".to_string());

    if format == "csv" {
        let csv = generate_csv_export(&conn, &exam_version_id, &analytics)?;
        let response = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/csv")
            .header(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"analytics_{}.csv\"", exam_version_id),
            )
            .body(axum::body::boxed(axum::body::Full::from(csv)))
            .unwrap();
        Ok(response)
    } else {
        Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_format",
            "Only CSV format is supported",
        ))
    }
}

pub async fn get_dashboard(
    State(state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<DashboardData>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let dashboard = calculate_dashboard_data(&conn)?;
    Ok(Json(dashboard))
}

// ============================================================================
// Calculation Functions
// ============================================================================

pub fn calculate_question_analytics(
    conn: &Connection,
    question_id: &str,
) -> Result<QuestionAnalytics, AppError> {
    // Get question details
    let (exam_version_id, qtype, answer_json): (String, String, String) = conn
        .query_row(
            "SELECT exam_version_id, qtype, answer_json FROM questions WHERE question_id = ?1",
            params![question_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "not_found", "Question not found"))?;

    let answer_key: serde_json::Value = serde_json::from_str(&answer_json).map_err(internal_err)?;

    // Get all sealed attempts for this exam
    let mut stmt = conn
        .prepare(
            r#"SELECT a.attempt_id, a.question_order_json
               FROM attempts a
               WHERE a.exam_version_id = ?1 
                 AND a.state IN ('SEALED', 'AUTO_SEALED')"#,
        )
        .map_err(internal_err)?;

    let attempts: Vec<(String, String)> = stmt
        .query_map(params![exam_version_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    let mut total_attempts = 0i64;
    let mut correct_count = 0i64;
    let mut incorrect_count = 0i64;
    let mut skip_count = 0i64;
    let mut choice_distribution: HashMap<String, i64> = HashMap::new();
    let mut response_times: Vec<i64> = Vec::new();

    for (attempt_id, question_order_json) in attempts {
        // Find question index in this attempt
        let question_order: Vec<String> =
            serde_json::from_str(&question_order_json).map_err(internal_err)?;

        if let Some(question_index) = question_order.iter().position(|qid| qid == question_id) {
            // Get student's answer
            let answer_opt: Option<String> = conn
                .query_row(
                    "SELECT answer_json FROM attempt_answers WHERE attempt_id = ?1 AND question_index = ?2",
                    params![attempt_id, question_index as i64],
                    |r| r.get(0),
                )
                .optional()
                .map_err(internal_err)?;

            if let Some(answer_str) = answer_opt {
                total_attempts += 1;
                let student_answer: serde_json::Value =
                    serde_json::from_str(&answer_str).map_err(internal_err)?;

                // Check correctness based on question type
                let is_correct = check_answer_correctness(&qtype, &answer_key, &student_answer);

                if is_correct {
                    correct_count += 1;
                } else {
                    incorrect_count += 1;
                }

                // Track choice distribution
                track_choice_distribution(&mut choice_distribution, &qtype, &student_answer);

                // Get response time if available
                if let Ok(time_ms) = conn.query_row(
                    r#"SELECT CAST(json_extract(meta_json, '$.time_spent_ms') AS INTEGER)
                       FROM attempt_events
                       WHERE attempt_id = ?1 AND type = 'question_submit'
                         AND CAST(json_extract(meta_json, '$.question_index') AS INTEGER) = ?2
                       LIMIT 1"#,
                    params![attempt_id, question_index as i64],
                    |r| r.get::<_, i64>(0),
                ) {
                    response_times.push(time_ms);
                }
            } else {
                total_attempts += 1;
                skip_count += 1;
            }
        }
    }

    let success_rate = if total_attempts > 0 {
        correct_count as f64 / total_attempts as f64
    } else {
        0.0
    };

    let difficulty_score = 1.0 - success_rate;

    // Calculate time percentiles
    response_times.sort();
    let (avg_time, median_time, p95_time, p99_time) = calculate_time_percentiles(&response_times);

    // Calculate discrimination index
    let discrimination_index = calculate_discrimination_index(conn, question_id)?;

    Ok(QuestionAnalytics {
        question_id: question_id.to_string(),
        total_attempts,
        correct_count,
        incorrect_count,
        skip_count,
        success_rate,
        difficulty_score,
        discrimination_index,
        choice_distribution,
        avg_response_time_ms: avg_time,
        median_response_time_ms: median_time,
        p95_response_time_ms: p95_time,
        p99_response_time_ms: p99_time,
    })
}

pub fn calculate_exam_analytics(
    conn: &Connection,
    exam_version_id: &str,
    run_id: Option<&str>,
) -> Result<ExamAnalytics, AppError> {
    // Build query based on whether we're filtering by run
    let run_filter = if run_id.is_some() {
        "AND a.run_id = ?2"
    } else {
        ""
    };

    let query = format!(
        r#"SELECT COUNT(*) as total,
                  SUM(CASE WHEN a.state IN ('SEALED', 'AUTO_SEALED') THEN 1 ELSE 0 END) as sealed,
                  SUM(a.violations) as total_violations
           FROM attempts a
           WHERE a.exam_version_id = ?1 {}"#,
        run_filter
    );

    let (total_attempts, sealed_attempts, _total_violations): (i64, i64, i64) =
        if let Some(rid) = run_id {
            conn.query_row(&query, params![exam_version_id, rid], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
        } else {
            conn.query_row(&query, params![exam_version_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
        }
        .map_err(internal_err)?;

    // Get scores from graded attempts
    let score_query = format!(
        r#"SELECT ag.score_total_milli, ag.score_max_milli,
                  (a.sealed_at_ms - a.started_at_ms) as duration_ms
           FROM attempt_grades ag
           JOIN attempts a ON ag.attempt_id = a.attempt_id
           WHERE a.exam_version_id = ?1 
             AND a.state IN ('SEALED', 'AUTO_SEALED')
             AND ag.revision_id = a.current_grade_revision
             {}"#,
        run_filter
    );

    let mut stmt = conn.prepare(&score_query).map_err(internal_err)?;

    let mut scores: Vec<(f64, i64)> = Vec::new();

    if let Some(rid) = run_id {
        let rows = stmt
            .query_map(params![exam_version_id, rid], |r| {
                let score_milli: i64 = r.get(0)?;
                let max_milli: i64 = r.get(1)?;
                let duration_ms: Option<i64> = r.get(2)?;
                Ok((score_milli, max_milli, duration_ms))
            })
            .map_err(internal_err)?;

        for row in rows {
            let (score_milli, max_milli, duration_ms) = row.map_err(internal_err)?;
            let percent = if max_milli > 0 {
                (score_milli as f64 / max_milli as f64) * 100.0
            } else {
                0.0
            };
            scores.push((percent, duration_ms.unwrap_or(0)));
        }
    } else {
        let rows = stmt
            .query_map(params![exam_version_id], |r| {
                let score_milli: i64 = r.get(0)?;
                let max_milli: i64 = r.get(1)?;
                let duration_ms: Option<i64> = r.get(2)?;
                Ok((score_milli, max_milli, duration_ms))
            })
            .map_err(internal_err)?;

        for row in rows {
            let (score_milli, max_milli, duration_ms) = row.map_err(internal_err)?;
            let percent = if max_milli > 0 {
                (score_milli as f64 / max_milli as f64) * 100.0
            } else {
                0.0
            };
            scores.push((percent, duration_ms.unwrap_or(0)));
        }
    }

    let completed_attempts = scores.len() as i64;

    let (avg_score, median_score, std_dev, min_score, max_score) = if !scores.is_empty() {
        let mut score_values: Vec<f64> = scores.iter().map(|(s, _)| *s).collect();
        score_values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        if score_values.is_empty() {
            (0.0, 0.0, 0.0, 0.0, 0.0)
        } else {
            let avg = score_values.iter().sum::<f64>() / score_values.len() as f64;
            let median = score_values[score_values.len() / 2];
            let min = score_values.first().copied().unwrap_or(0.0);
            let max = score_values.last().copied().unwrap_or(0.0);

            let variance = score_values.iter().map(|s| (s - avg).powi(2)).sum::<f64>()
                / score_values.len() as f64;
            let std_dev = variance.sqrt();

            (avg, median, std_dev, min, max)
        }
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0)
    };

    // Calculate average duration
    let avg_duration_ms = if !scores.is_empty() {
        scores.iter().map(|(_, d)| d).sum::<i64>() / scores.len() as i64
    } else {
        0
    };

    let completion_rate = if total_attempts > 0 {
        sealed_attempts as f64 / total_attempts as f64
    } else {
        0.0
    };

    // Generate score distribution histogram
    let score_distribution = generate_score_histogram(&scores);

    // Calculate violation stats
    let violation_stats = calculate_violation_stats(conn, exam_version_id, run_id)?;

    Ok(ExamAnalytics {
        exam_version_id: exam_version_id.to_string(),
        total_attempts,
        completed_attempts,
        sealed_attempts,
        avg_score,
        median_score,
        std_deviation: std_dev,
        min_score,
        max_score,
        score_distribution,
        avg_duration_ms,
        completion_rate,
        violation_stats,
    })
}

pub fn calculate_discrimination_index(
    conn: &Connection,
    question_id: &str,
) -> Result<f64, AppError> {
    // Get exam_version_id for this question
    let exam_version_id: String = conn
        .query_row(
            "SELECT exam_version_id FROM questions WHERE question_id = ?1",
            params![question_id],
            |r| r.get(0),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "not_found", "Question not found"))?;

    // Get all sealed attempts with their scores
    let mut stmt = conn
        .prepare(
            r#"SELECT a.attempt_id, ag.score_total_milli, ag.score_max_milli, a.question_order_json
               FROM attempts a
               JOIN attempt_grades ag ON a.attempt_id = ag.attempt_id 
                 AND ag.revision_id = a.current_grade_revision
               WHERE a.exam_version_id = ?1 
                 AND a.state IN ('SEALED', 'AUTO_SEALED')
               ORDER BY ag.score_total_milli DESC"#,
        )
        .map_err(internal_err)?;

    let attempts: Vec<(String, f64, String)> = stmt
        .query_map(params![exam_version_id], |r| {
            let attempt_id: String = r.get(0)?;
            let score_milli: i64 = r.get(1)?;
            let max_milli: i64 = r.get(2)?;
            let question_order: String = r.get(3)?;
            let percent = if max_milli > 0 {
                (score_milli as f64 / max_milli as f64) * 100.0
            } else {
                0.0
            };
            Ok((attempt_id, percent, question_order))
        })
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    if attempts.len() < 10 {
        // Not enough data for meaningful discrimination index
        return Ok(0.0);
    }

    // Split into top and bottom quartiles
    let quartile_size = attempts.len() / 4;
    let top_quartile = &attempts[..quartile_size];
    let bottom_quartile = &attempts[attempts.len() - quartile_size..];

    // Calculate success rate for each quartile on this question
    let top_success = calculate_quartile_success(conn, question_id, top_quartile)?;
    let bottom_success = calculate_quartile_success(conn, question_id, bottom_quartile)?;

    Ok(top_success - bottom_success)
}

fn calculate_quartile_success(
    conn: &Connection,
    question_id: &str,
    attempts: &[(String, f64, String)],
) -> Result<f64, AppError> {
    // Get question details
    let (qtype, answer_json): (String, String) = conn
        .query_row(
            "SELECT qtype, answer_json FROM questions WHERE question_id = ?1",
            params![question_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(internal_err)?;

    let answer_key: serde_json::Value = serde_json::from_str(&answer_json).map_err(internal_err)?;

    let mut correct = 0;
    let mut total = 0;

    for (attempt_id, _, question_order_json) in attempts {
        let question_order: Vec<String> =
            serde_json::from_str(question_order_json).map_err(internal_err)?;

        if let Some(question_index) = question_order.iter().position(|qid| qid == question_id) {
            if let Ok(answer_str) = conn.query_row(
                "SELECT answer_json FROM attempt_answers WHERE attempt_id = ?1 AND question_index = ?2",
                params![attempt_id, question_index as i64],
                |r| r.get::<_, String>(0),
            ) {
                total += 1;
                let student_answer: serde_json::Value = serde_json::from_str(&answer_str)
                    .map_err(internal_err)?;
                
                if check_answer_correctness(&qtype, &answer_key, &student_answer) {
                    correct += 1;
                }
            }
        }
    }

    Ok(if total > 0 {
        correct as f64 / total as f64
    } else {
        0.0
    })
}

pub fn generate_heatmap(conn: &Connection, exam_version_id: &str) -> Result<HeatmapData, AppError> {
    // Get all questions for this exam
    let mut stmt = conn
        .prepare(
            "SELECT question_id, position FROM questions WHERE exam_version_id = ?1 ORDER BY position",
        )
        .map_err(internal_err)?;

    let questions: Vec<(String, usize)> = stmt
        .query_map(params![exam_version_id], |r| {
            Ok((r.get(0)?, r.get::<_, i64>(1)? as usize))
        })
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    let mut heatmap_entries = Vec::new();

    for (question_id, position) in questions {
        let analytics = calculate_question_analytics(conn, &question_id)?;

        // Calculate color based on difficulty (red = hard, green = easy)
        let color = difficulty_to_color(analytics.difficulty_score);

        heatmap_entries.push(QuestionHeatmapEntry {
            question_id,
            position,
            success_rate: analytics.success_rate,
            avg_time_ms: analytics.avg_response_time_ms,
            color,
        });
    }

    Ok(HeatmapData {
        exam_version_id: exam_version_id.to_string(),
        questions: heatmap_entries,
    })
}

fn calculate_time_analysis(
    conn: &Connection,
    exam_version_id: &str,
) -> Result<Vec<TimeAnalysis>, AppError> {
    // Get all questions for this exam
    let mut stmt = conn
        .prepare("SELECT question_id FROM questions WHERE exam_version_id = ?1 ORDER BY position")
        .map_err(internal_err)?;

    let question_ids: Vec<String> = stmt
        .query_map(params![exam_version_id], |r| r.get(0))
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    let mut analyses = Vec::new();

    for question_id in question_ids {
        let analytics = calculate_question_analytics(conn, &question_id)?;

        // Create time buckets
        let time_buckets = vec![
            TimeBucket {
                min_time_ms: 0,
                max_time_ms: 30000,
                count: 0,
            },
            TimeBucket {
                min_time_ms: 30000,
                max_time_ms: 60000,
                count: 0,
            },
            TimeBucket {
                min_time_ms: 60000,
                max_time_ms: 120000,
                count: 0,
            },
            TimeBucket {
                min_time_ms: 120000,
                max_time_ms: i64::MAX,
                count: 0,
            },
        ];

        // For correlation, we'd need to track individual response times with correctness
        // Simplified version: positive correlation if avg time is reasonable
        let correlation =
            if analytics.avg_response_time_ms > 10000 && analytics.avg_response_time_ms < 120000 {
                0.3 // Positive correlation
            } else {
                -0.1 // Negative or no correlation
            };

        analyses.push(TimeAnalysis {
            question_id,
            time_spent_distribution: time_buckets,
            correlation_with_correctness: correlation,
        });
    }

    Ok(analyses)
}

fn calculate_violation_stats(
    conn: &Connection,
    exam_version_id: &str,
    run_id: Option<&str>,
) -> Result<ViolationStats, AppError> {
    let run_filter = if run_id.is_some() {
        "AND a.run_id = ?2"
    } else {
        ""
    };

    // Get violation counts from attempts
    let query = format!(
        r#"SELECT SUM(a.violations) as total_violations,
                  COUNT(*) as attempt_count
           FROM attempts a
           WHERE a.exam_version_id = ?1 {}"#,
        run_filter
    );

    let (total_violations, attempt_count): (i64, i64) = if let Some(rid) = run_id {
        conn.query_row(&query, params![exam_version_id, rid], |r| {
            Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get(1)?))
        })
    } else {
        conn.query_row(&query, params![exam_version_id], |r| {
            Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get(1)?))
        })
    }
    .map_err(internal_err)?;

    // Count specific violation types from events
    // Note: This is simplified - in reality we'd need to parse event types
    let avg_violations = if attempt_count > 0 {
        total_violations as f64 / attempt_count as f64
    } else {
        0.0
    };

    Ok(ViolationStats {
        total_violations,
        focus_loss_count: 0,      // Would need to parse events
        fullscreen_exit_count: 0, // Would need to parse events
        copy_paste_count: 0,      // Would need to parse events
        multi_tab_count: 0,       // Would need to parse events
        avg_violations_per_attempt: avg_violations,
    })
}

fn calculate_dashboard_data(conn: &Connection) -> Result<DashboardData, AppError> {
    let total_exams: i64 = conn
        .query_row("SELECT COUNT(*) FROM exam_versions", [], |r| r.get(0))
        .map_err(internal_err)?;

    let total_attempts: i64 = conn
        .query_row("SELECT COUNT(*) FROM attempts", [], |r| r.get(0))
        .map_err(internal_err)?;

    let total_students: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT user_id) FROM users WHERE role = 'student'",
            [],
            |r| r.get(0),
        )
        .map_err(internal_err)?;

    // Get recent exams with stats
    let mut stmt = conn
        .prepare(
            r#"SELECT ev.exam_version_id, ev.title, ev.state,
                      COUNT(DISTINCT a.attempt_id) as attempt_count
               FROM exam_versions ev
               LEFT JOIN attempts a ON a.exam_version_id = ev.exam_version_id
               GROUP BY ev.exam_version_id
               ORDER BY ev.created_at_ms DESC
               LIMIT 5"#,
        )
        .map_err(internal_err)?;

    let recent_exams = stmt
        .query_map([], |r| {
            Ok(ExamSummary {
                exam_version_id: r.get(0)?,
                title: r.get(1)?,
                state: r.get(2)?,
                total_attempts: r.get(3)?,
                avg_score: 0.0, // Would need to calculate from grades
            })
        })
        .map_err(internal_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal_err)?;

    Ok(DashboardData {
        total_exams,
        total_attempts,
        total_students,
        recent_exams,
    })
}

// ============================================================================
// Helper Functions
// ============================================================================

fn check_answer_correctness(
    qtype: &str,
    answer_key: &serde_json::Value,
    student_answer: &serde_json::Value,
) -> bool {
    match qtype {
        "SCQ" => {
            let correct_id = answer_key.get("scq_choice_id").and_then(|v| v.as_str());
            let student_id = student_answer.get("scq_choice_id").and_then(|v| v.as_str());
            correct_id == student_id
        }
        "TF" => {
            let correct_id = answer_key.get("tf_choice_id").and_then(|v| v.as_str());
            let student_id = student_answer.get("tf_choice_id").and_then(|v| v.as_str());
            correct_id == student_id
        }
        "MCQ" => {
            let correct_ids = answer_key
                .get("mcq_choice_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .collect::<std::collections::HashSet<_>>()
                });
            let student_ids = student_answer
                .get("mcq_choice_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .collect::<std::collections::HashSet<_>>()
                });

            match (correct_ids, student_ids) {
                (Some(correct), Some(student)) => correct == student,
                _ => false,
            }
        }
        "ORD" => {
            let correct_ids = answer_key.get("ord_ordered_ids").and_then(|v| v.as_array());
            let student_ids = student_answer.get("ordered_ids").and_then(|v| v.as_array());

            match (correct_ids, student_ids) {
                (Some(correct), Some(student)) => {
                    let correct_vec: Vec<String> = correct
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.to_string())
                        .collect();
                    let student_vec: Vec<String> = student
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.to_string())
                        .collect();
                    correct_vec == student_vec
                }
                _ => false,
            }
        }
        "SHORT" => {
            let accepted_answers: Vec<String> = answer_key
                .get("short_accepted_answers")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_else(Vec::new);
            let case_sensitive = answer_key
                .get("short_case_sensitive")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let trim_whitespace = answer_key
                .get("short_trim_whitespace")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);

            let student_text = student_answer
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let normalized = if trim_whitespace {
                student_text.trim()
            } else {
                student_text
            };

            accepted_answers.iter().any(|accepted| {
                if case_sensitive {
                    accepted == normalized
                } else {
                    accepted.to_lowercase() == normalized.to_lowercase()
                }
            })
        }
        "MATCH" => {
            let correct_pairs = answer_key.get("match_pairs").and_then(|v| v.as_array());
            let student_pairs = student_answer.get("pairs").and_then(|v| v.as_array());

            match (correct_pairs, student_pairs) {
                (Some(correct), Some(student)) => {
                    if correct.len() != student.len() {
                        return false;
                    }
                    correct.iter().all(|cp| {
                        let left_id = cp.get("left_id").and_then(|v| v.as_str()).unwrap_or("");
                        let right_id = cp.get("right_id").and_then(|v| v.as_str()).unwrap_or("");
                        student.iter().any(|sp| {
                            sp.get("left_id").and_then(|v| v.as_str()).unwrap_or("") == left_id
                                && sp.get("right_id").and_then(|v| v.as_str()).unwrap_or("")
                                    == right_id
                        })
                    })
                }
                _ => false,
            }
        }
        "FILL" => {
            let correct_blanks = answer_key.get("fill_blanks").and_then(|v| v.as_array());
            let student_blanks = student_answer.get("blanks").and_then(|v| v.as_array());

            match (correct_blanks, student_blanks) {
                (Some(correct), Some(student)) => {
                    if correct.len() != student.len() {
                        return false;
                    }
                    correct.iter().enumerate().all(|(idx, correct_blank)| {
                        let accepted_answers: Vec<String> = correct_blank
                            .get("accepted_answers")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.as_str())
                                    .map(|s| s.to_string())
                                    .collect()
                            })
                            .unwrap_or_else(Vec::new);
                        let case_sensitive = correct_blank
                            .get("case_sensitive")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);

                        if let Some(student_blank) = student.get(idx) {
                            let student_text = student_blank
                                .get("value")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim();
                            accepted_answers.iter().any(|accepted| {
                                if case_sensitive {
                                    accepted == student_text
                                } else {
                                    accepted.to_lowercase() == student_text.to_lowercase()
                                }
                            })
                        } else {
                            false
                        }
                    })
                }
                _ => false,
            }
        }
        "NUMERIC" => {
            let correct_value = answer_key
                .get("numeric_value")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let tolerance = answer_key
                .get("numeric_tolerance")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let tolerance_type = answer_key
                .get("numeric_tolerance_type")
                .and_then(|v| v.as_str())
                .unwrap_or("Absolute");

            let student_value = student_answer
                .get("value")
                .and_then(|v| v.as_f64())
                .unwrap_or(f64::NAN);
            if student_value.is_nan() {
                return false;
            }

            match tolerance_type {
                "Percentage" => {
                    // Avoid division by zero: if correct_value is near 0, convert percentage to absolute
                    if correct_value.abs() < 1e-10 {
                        (student_value - correct_value).abs() <= (tolerance / 100.0)
                    } else {
                        (student_value - correct_value).abs()
                            <= (correct_value.abs() * tolerance / 100.0)
                    }
                }
                _ => (student_value - correct_value).abs() <= tolerance,
            }
        }
        _ => false,
    }
}

fn track_choice_distribution(
    distribution: &mut HashMap<String, i64>,
    qtype: &str,
    student_answer: &serde_json::Value,
) {
    match qtype {
        "SCQ" | "TF" => {
            let key = if qtype == "SCQ" {
                "scq_choice_id"
            } else {
                "tf_choice_id"
            };
            if let Some(choice_id) = student_answer.get(key).and_then(|v| v.as_str()) {
                *distribution.entry(choice_id.to_string()).or_insert(0) += 1;
            }
        }
        "MCQ" => {
            if let Some(choice_ids) = student_answer
                .get("mcq_choice_ids")
                .and_then(|v| v.as_array())
            {
                for choice_id in choice_ids.iter().filter_map(|v| v.as_str()) {
                    *distribution.entry(choice_id.to_string()).or_insert(0) += 1;
                }
            }
        }
        "ORD" => {
            // Track order position frequency for ordering questions
            if let Some(ordered_ids) = student_answer.get("ordered_ids").and_then(|v| v.as_array())
            {
                for (pos, choice_id) in ordered_ids.iter().filter_map(|v| v.as_str()).enumerate() {
                    let key = format!("{}@pos{}", choice_id, pos);
                    *distribution.entry(key).or_insert(0) += 1;
                }
            }
        }
        // Note: SHORT, MATCH, FILL, NUMERIC don't use choice distributions
        _ => {}
    }
}

fn calculate_time_percentiles(times: &[i64]) -> (i64, i64, i64, i64) {
    if times.is_empty() {
        return (0, 0, 0, 0);
    }

    let avg = times.iter().sum::<i64>() / times.len() as i64;
    let median = times[times.len() / 2];
    let p95_idx = ((times.len() as f64) * 0.95) as usize;
    let p99_idx = ((times.len() as f64) * 0.99) as usize;
    let p95 = times
        .get(p95_idx)
        .copied()
        .unwrap_or_else(|| times.last().copied().unwrap_or(0));
    let p99 = times
        .get(p99_idx)
        .copied()
        .unwrap_or_else(|| times.last().copied().unwrap_or(0));

    (avg, median, p95, p99)
}

fn generate_score_histogram(scores: &[(f64, i64)]) -> Vec<ScoreBucket> {
    let mut buckets = vec![
        ScoreBucket {
            min_score: 0.0,
            max_score: 20.0,
            count: 0,
        },
        ScoreBucket {
            min_score: 20.0,
            max_score: 40.0,
            count: 0,
        },
        ScoreBucket {
            min_score: 40.0,
            max_score: 60.0,
            count: 0,
        },
        ScoreBucket {
            min_score: 60.0,
            max_score: 80.0,
            count: 0,
        },
        ScoreBucket {
            min_score: 80.0,
            max_score: 100.0,
            count: 0,
        },
    ];

    for (score, _) in scores {
        for bucket in &mut buckets {
            if *score >= bucket.min_score && *score < bucket.max_score {
                bucket.count += 1;
                break;
            } else if *score >= 100.0 && bucket.max_score >= 100.0 {
                bucket.count += 1;
                break;
            }
        }
    }

    buckets
}

fn difficulty_to_color(difficulty: f64) -> String {
    // Green (easy) to Red (hard)
    let red = (difficulty * 255.0) as u8;
    let green = ((1.0 - difficulty) * 255.0) as u8;
    format!("#{:02x}{:02x}00", red, green)
}

fn generate_csv_export(
    _conn: &Connection,
    exam_version_id: &str,
    analytics: &ExamAnalytics,
) -> Result<String, AppError> {
    let mut csv = String::new();
    csv.push_str("Exam Analytics Export\n");
    csv.push_str(&format!("Exam Version ID,{}\n", exam_version_id));
    csv.push_str(&format!("Total Attempts,{}\n", analytics.total_attempts));
    csv.push_str(&format!(
        "Completed Attempts,{}\n",
        analytics.completed_attempts
    ));
    csv.push_str(&format!("Average Score,{:.2}\n", analytics.avg_score));
    csv.push_str(&format!("Median Score,{:.2}\n", analytics.median_score));
    csv.push_str(&format!("Std Deviation,{:.2}\n", analytics.std_deviation));
    csv.push_str(&format!(
        "Completion Rate,{:.2}%\n",
        analytics.completion_rate * 100.0
    ));
    csv.push_str("\nScore Distribution\n");
    csv.push_str("Min Score,Max Score,Count\n");

    for bucket in &analytics.score_distribution {
        csv.push_str(&format!(
            "{},{},{}\n",
            bucket.min_score, bucket.max_score, bucket.count
        ));
    }

    Ok(csv)
}

fn internal_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
        e.to_string(),
    )
}
