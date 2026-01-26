use crate::error::AppError;
use crate::models::AuthContext;
use crate::util::now_ms;
use axum::body::{boxed, Body};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write as IoWrite;
use uuid::Uuid;
use zip::write::FileOptions;
use zip::ZipWriter;

#[derive(Debug, Deserialize)]
pub struct CohortFilterQuery {
    pub cohort_id: Option<String>,
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnonymizedResult {
    pub candidate_number: i32,
    pub attempt_id: String,
    pub score_total_milli: i64,
    pub score_max_milli: i64,
    pub score_percent: f64,
    pub sealed_at_ms: i64,
    pub violations: i64,
}

pub fn router() -> axum::Router<crate::state::AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/grader/exam/:exam_version_id/results", get(get_results))
        .route(
            "/grader/exam/:exam_version_id/results/anonymized",
            get(get_exam_results_anonymized),
        )
        .route(
            "/grader/exam/:exam_version_id/analytics",
            get(get_analytics),
        )
        .route("/grader/exam/:exam_version_id/sessions", get(get_sessions))
        .route("/grader/exam/:exam_version_id/regrade", post(post_regrade))
        .route(
            "/grader/attempt/:attempt_id/evidence.zip",
            get(get_evidence_zip),
        )
}

#[derive(Debug, Serialize)]
pub struct ExamRunRow {
    pub run_id: String,
    pub started_at_ms: i64,
    pub closed_at_ms: Option<i64>,
    pub count_sealed: i64,
}

pub async fn get_sessions(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<ExamRunRow>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare(
            r#"SELECT r.run_id, r.started_at_ms, r.closed_at_ms,
                      (SELECT COUNT(1) FROM attempts a
                       WHERE a.exam_version_id=?1 AND a.run_id=r.run_id AND a.state IN ('SEALED','AUTO_SEALED')) AS sealed_count
               FROM exam_runs r
               WHERE r.exam_version_id=?1
               ORDER BY r.started_at_ms DESC"#,
        )
        .map_err(internal_err)?;

    let rows = stmt
        .query_map(params![&exam_version_id], |r| {
            Ok(ExamRunRow {
                run_id: r.get(0)?,
                started_at_ms: r.get(1)?,
                closed_at_ms: r.get(2)?,
                count_sealed: r.get(3)?,
            })
        })
        .map_err(internal_err)?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(internal_err)?);
    }
    Ok(Json(out))
}

#[derive(Debug, Serialize)]
pub struct ResultRow {
    pub attempt_id: String,
    pub username: String,
    pub state: String,
    pub started_at_ms: Option<i64>,
    pub sealed_at_ms: Option<i64>,
    pub sealed_reason: Option<String>,
    pub grade_revision: i64,
    pub score_total_milli: Option<i64>,
    pub score_max_milli: Option<i64>,
    pub percent_x10: Option<i64>,
}

pub async fn get_results(
    State(state): State<crate::state::AppState>,
    headers: axum::http::HeaderMap,
    Path(exam_version_id): Path<String>,
    Query(q): Query<CohortFilterQuery>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<Vec<ResultRow>>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let cohort_id = q.cohort_id.clone();
    let run_id = q.run_id.clone();
    if let Some(ref cid) = cohort_id {
        let exists: Option<String> = conn
            .query_row(
                "SELECT cohort_id FROM cohorts WHERE cohort_id=?1",
                params![cid],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal_err)?;
        if exists.is_none() {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "cohort_not_found",
                "Invalid cohort_id.",
            ));
        }
    }

    if let Some(ref rid) = run_id {
        let exists: Option<String> = conn
            .query_row(
                "SELECT run_id FROM exam_runs WHERE run_id=?1 AND exam_version_id=?2",
                params![rid, &exam_version_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal_err)?;
        if exists.is_none() {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "run_not_found",
                "Invalid run_id.",
            ));
        }
    }

    if let Some(link_id) = crate::access_links::consume_if_present(
        &state,
        &mut conn,
        &headers,
        &exam_version_id,
        crate::access_links::Audience::Grader,
        ctx.user_id,
    )? {
        tracing::info!(%link_id, exam_version_id = %exam_version_id, "exam access link consumed (grader)");
    }

    let mut stmt = conn
        .prepare(
            r#"SELECT a.attempt_id, u.username, a.state, a.started_at_ms, a.sealed_at_ms, a.sealed_reason, a.current_grade_revision,
                      g.score_total_milli, g.score_max_milli, g.percent_x10
               FROM attempts a
               JOIN users u ON u.user_id = a.user_id
               LEFT JOIN attempt_grades g ON g.attempt_id = a.attempt_id AND g.revision_id = a.current_grade_revision
               WHERE a.exam_version_id=?1 AND a.state IN ('SEALED','AUTO_SEALED')
                   AND (?2 IS NULL OR a.user_id IN (SELECT user_id FROM cohort_members WHERE cohort_id=?2))
                    AND (?3 IS NULL OR a.run_id=?3)
               ORDER BY a.sealed_at_ms ASC"#,
        )
        .map_err(internal_err)?;

    let rows = stmt
        .query_map(
            params![&exam_version_id, cohort_id.as_deref(), run_id.as_deref()],
            |r| {
                Ok(ResultRow {
                    attempt_id: r.get(0)?,
                    username: r.get(1)?,
                    state: r.get(2)?,
                    started_at_ms: r.get(3)?,
                    sealed_at_ms: r.get(4)?,
                    sealed_reason: r.get(5)?,
                    grade_revision: r.get::<_, i64>(6)?,
                    score_total_milli: r.get(7)?,
                    score_max_milli: r.get(8)?,
                    percent_x10: r.get(9)?,
                })
            },
        )
        .map_err(internal_err)?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(internal_err)?);
    }
    Ok(Json(out))
}

pub async fn get_exam_results_anonymized(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<Vec<AnonymizedResult>>, AppError> {
    use crate::models::Role;

    if ctx.role != Role::Grader && ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Grader or Admin role required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare(
            "SELECT attempt_id, score_total_milli, score_max_milli, sealed_at_ms, violations
         FROM attempts 
         WHERE exam_version_id = ? AND state IN ('SEALED', 'AUTO_SEALED')
         ORDER BY sealed_at_ms ASC",
        )
        .map_err(internal_err)?;

    let mut results = Vec::new();
    let mut candidate_num = 1;

    for row in stmt
        .query_map([&exam_version_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(internal_err)?
    {
        let (attempt_id, score, max_score, sealed_at, violations) = row.map_err(internal_err)?;
        let percent = if max_score > 0 {
            (score as f64 / max_score as f64) * 100.0
        } else {
            0.0
        };

        results.push(AnonymizedResult {
            candidate_number: candidate_num,
            attempt_id,
            score_total_milli: score,
            score_max_milli: max_score,
            score_percent: percent,
            sealed_at_ms: sealed_at,
            violations,
        });
        candidate_num += 1;
    }

    Ok(Json(results))
}

#[derive(Debug, Serialize)]
pub struct TimingStats {
    pub count: usize,
    pub p50_ms: Option<i64>,
    pub p95_ms: Option<i64>,
    pub p99_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ChoiceStat {
    pub id: String,
    pub label: String,
    pub selected: i64,
}

#[derive(Debug, Serialize)]
pub struct QuestionAnalytics {
    pub question_index: i64,
    pub question_id: String,
    pub qtype: String,
    pub stem: String,
    pub weight_milli: i64,
    pub correct: Value,
    pub choices: Vec<ChoiceStat>,

    pub total_count: i64,
    pub wrong_count: i64,
    pub wrong_rate_x10: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most_common_wrong_choice_id: Option<String>,

    pub timing: TimingStats,
}

#[derive(Debug, Serialize)]
pub struct AnalyticsResponse {
    pub exam_version_id: String,
    pub sealed_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cohort_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,

    pub timing_total: TimingStats,
    pub questions: Vec<QuestionAnalytics>,
}

pub async fn get_analytics(
    State(state): State<crate::state::AppState>,
    headers: axum::http::HeaderMap,
    Path(exam_version_id): Path<String>,
    Query(q): Query<CohortFilterQuery>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<AnalyticsResponse>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let cohort_id = q
        .cohort_id
        .clone()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let run_id = q
        .run_id
        .clone()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(ref cid) = cohort_id {
        let exists: Option<String> = conn
            .query_row(
                "SELECT cohort_id FROM cohorts WHERE cohort_id=?1",
                params![cid],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal_err)?;
        if exists.is_none() {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "cohort_not_found",
                "Invalid cohort_id.",
            ));
        }
    }
    if let Some(ref rid) = run_id {
        let exists: Option<String> = conn
            .query_row(
                "SELECT run_id FROM exam_runs WHERE run_id=?1 AND exam_version_id=?2",
                params![rid, &exam_version_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal_err)?;
        if exists.is_none() {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "run_not_found",
                "Invalid run_id.",
            ));
        }
    }

    // Access link (grader audience) support.
    if let Some(link_id) = crate::access_links::consume_if_present(
        &state,
        &mut conn,
        &headers,
        &exam_version_id,
        crate::access_links::Audience::Grader,
        ctx.user_id,
    )? {
        tracing::info!(%link_id, exam_version_id = %exam_version_id, "access_link consumed (grader)");
    }

    // Fetch questions in exam order.
    let mut qstmt = conn
        .prepare(
            "SELECT question_id, qtype, stem, choices_json, answer_json, weight_milli, position
             FROM questions WHERE exam_version_id=?1 ORDER BY position ASC",
        )
        .map_err(internal_err)?;
    let qrows = qstmt
        .query_map(params![&exam_version_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })
        .map_err(internal_err)?;

    let mut qmeta: Vec<(String, String, String, String, String, i64)> = Vec::new(); // (qid,qtype,stem,choices_json,answer_json,weight)
    for row in qrows {
        let (qid, qtype, stem, choices_json, answer_json, weight, _pos) =
            row.map_err(internal_err)?;
        qmeta.push((qid, qtype, stem, choices_json, answer_json, weight));
    }
    let qcount = qmeta.len() as i64;

    // Population: sealed attempts (used for timing_total + per question timing).
    let mut attempts: Vec<(String, i64, i64)> = Vec::new(); // (attempt_id, started_at, sealed_at)
    {
        let mut stmt = conn
            .prepare(
                r#"SELECT attempt_id, started_at_ms, sealed_at_ms
                   FROM attempts
                   WHERE exam_version_id=?1
                     AND state IN ('SEALED','AUTO_SEALED')
                     AND started_at_ms IS NOT NULL AND sealed_at_ms IS NOT NULL
                     AND (?2 IS NULL OR user_id IN (SELECT user_id FROM cohort_members WHERE cohort_id=?2))
                     AND (?3 IS NULL OR run_id=?3)
                   ORDER BY sealed_at_ms ASC"#,
            )
            .map_err(internal_err)?;
        let rows = stmt
            .query_map(
                params![&exam_version_id, cohort_id.as_deref(), run_id.as_deref()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                },
            )
            .map_err(internal_err)?;
        for row in rows {
            let (aid, s, e) = row.map_err(internal_err)?;
            if e >= s {
                attempts.push((aid, s, e));
            }
        }
    }
    let sealed_count = attempts.len() as i64;

    // Timing total
    let mut durations_total: Vec<i64> = attempts.iter().map(|(_id, s, e)| e - s).collect();
    durations_total.sort();
    let timing_total = TimingStats {
        count: durations_total.len(),
        p50_ms: quantile_ms(&durations_total, 0.50),
        p95_ms: quantile_ms(&durations_total, 0.95),
        p99_ms: quantile_ms(&durations_total, 0.99),
    };

    // Preload answers (for heatmaps + wrong stats).
    let mut answer_counts: std::collections::HashMap<(i64, String), i64> =
        std::collections::HashMap::new();
    let mut answers_by_attempt: std::collections::HashMap<
        String,
        std::collections::HashMap<i64, Value>,
    > = std::collections::HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                r#"SELECT aa.attempt_id, aa.question_index, aa.answer_json
                   FROM attempt_answers aa
                   JOIN attempts a ON a.attempt_id = aa.attempt_id
                   WHERE a.exam_version_id=?1
                     AND a.state IN ('SEALED','AUTO_SEALED')
                     AND a.started_at_ms IS NOT NULL AND a.sealed_at_ms IS NOT NULL
                     AND (?2 IS NULL OR a.user_id IN (SELECT user_id FROM cohort_members WHERE cohort_id=?2))
                     AND (?3 IS NULL OR a.run_id=?3)"#,
            )
            .map_err(internal_err)?;
        let rows = stmt
            .query_map(
                params![&exam_version_id, cohort_id.as_deref(), run_id.as_deref()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .map_err(internal_err)?;
        for row in rows {
            let (aid, qidx, aj) = row.map_err(internal_err)?;
            let v: Value = serde_json::from_str(&aj).unwrap_or(json!({}));
            answers_by_attempt
                .entry(aid.clone())
                .or_default()
                .insert(qidx, v.clone());

            if let Some(cid) = v.get("choice_id").and_then(|x| x.as_str()) {
                *answer_counts.entry((qidx, cid.to_string())).or_insert(0) += 1;
            }
            if let Some(arr) = v.get("choice_ids").and_then(|x| x.as_array()) {
                for x in arr.iter().filter_map(|x| x.as_str()) {
                    *answer_counts.entry((qidx, x.to_string())).or_insert(0) += 1;
                }
            }
        }
    }

    // Per-question timing reconstruction using attempt_qnav.
    let mut per_q_durations: Vec<Vec<i64>> = vec![Vec::with_capacity(attempts.len()); qmeta.len()];
    if !attempts.is_empty() && !qmeta.is_empty() {
        let mut attempt_times: std::collections::HashMap<String, (i64, i64)> =
            std::collections::HashMap::new();
        for (aid, s, e) in attempts.iter() {
            attempt_times.insert(aid.clone(), (*s, *e));
        }
        let mut processed: std::collections::HashSet<String> = std::collections::HashSet::new();

        let clamp_idx = |idx: i64| -> usize {
            if qcount <= 0 {
                return 0;
            }
            let mut v = idx;
            if v < 0 {
                v = 0;
            }
            if v > qcount - 1 {
                v = qcount - 1;
            }
            v as usize
        };

        let mut current_aid: Option<String> = None;
        let mut dt_by_q: Vec<i64> = vec![0; qmeta.len()];
        let mut current_idx: usize = 0;
        let mut last_ts: i64 = 0;
        let mut sealed_at: i64 = 0;

        let mut qstmt = conn
            .prepare(
                r#"SELECT q.attempt_id, q.ts_ms, q.to_idx
                   FROM attempt_qnav q
                   JOIN attempts a ON a.attempt_id = q.attempt_id
                   WHERE a.exam_version_id=?1
                     AND a.state IN ('SEALED','AUTO_SEALED')
                     AND a.started_at_ms IS NOT NULL AND a.sealed_at_ms IS NOT NULL
                     AND (?2 IS NULL OR a.user_id IN (SELECT user_id FROM cohort_members WHERE cohort_id=?2))
                     AND (?3 IS NULL OR a.run_id=?3)
                   ORDER BY q.attempt_id ASC, q.ts_ms ASC, q.seq ASC"#,
            )
            .map_err(internal_err)?;
        let rows = qstmt
            .query_map(
                params![&exam_version_id, cohort_id.as_deref(), run_id.as_deref()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                },
            )
            .map_err(internal_err)?;

        let mut finalize = |aid: &str,
                            dt_by_q: &mut Vec<i64>,
                            current_idx: usize,
                            last_ts: i64,
                            sealed_at: i64| {
            let mut dt = sealed_at - last_ts;
            if dt < 0 {
                dt = 0;
            }
            if current_idx < dt_by_q.len() {
                dt_by_q[current_idx] = dt_by_q[current_idx].saturating_add(dt);
            }
            // Push into per_q_durations
            for (qi, v) in dt_by_q.iter().enumerate() {
                per_q_durations[qi].push(*v);
            }
            processed.insert(aid.to_string());
        };

        for row in rows {
            let (aid, ts, to_idx) = row.map_err(internal_err)?;

            if current_aid.as_deref() != Some(&aid) {
                if let Some(prev) = current_aid.take() {
                    finalize(&prev, &mut dt_by_q, current_idx, last_ts, sealed_at);
                    dt_by_q.fill(0);
                }
                current_aid = Some(aid.clone());
                let (s, e) = attempt_times.get(&aid).cloned().unwrap_or((0, 0));
                last_ts = s;
                sealed_at = e;
                current_idx = 0;
            }

            let mut dt = ts - last_ts;
            if dt < 0 {
                dt = 0;
            }
            if current_idx < dt_by_q.len() {
                dt_by_q[current_idx] = dt_by_q[current_idx].saturating_add(dt);
            }
            last_ts = ts;
            current_idx = clamp_idx(to_idx);
        }

        if let Some(last) = current_aid.take() {
            finalize(&last, &mut dt_by_q, current_idx, last_ts, sealed_at);
        }

        // Attempts with no qnav rows: assume stayed on question 0.
        for (aid, s, e) in attempts.iter() {
            if processed.contains(aid) {
                continue;
            }
            let mut dtvec: Vec<i64> = vec![0; qmeta.len()];
            let mut dt = e - s;
            if dt < 0 {
                dt = 0;
            }
            if !dtvec.is_empty() {
                dtvec[0] = dt;
            }
            for (qi, v) in dtvec.iter().enumerate() {
                per_q_durations[qi].push(*v);
            }
        }
    }

    // Helpers for wrong stats
    let parse_correct_ids = |qtype: &str, answer_key_json: &str| -> Vec<String> {
        let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
        match qtype {
            "SCQ" => correct
                .get("scq_choice_id")
                .and_then(|v| v.as_str())
                .map(|s| vec![s.to_string()])
                .unwrap_or_else(Vec::new),
            "TF" => correct
                .get("tf_choice_id")
                .and_then(|v| v.as_str())
                .map(|s| vec![s.to_string()])
                .unwrap_or_else(Vec::new),
            "MCQ" => correct
                .get("mcq_choice_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(Vec::new),
            "ORD" => correct
                .get("ord_ordered_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(Vec::new),
            _ => Vec::new(),
        }
    };

    let is_correct =
        |qtype: &str, correct_ids: &[String], student_ans: &Value, answer_key_json: &str| -> bool {
            match qtype {
                "SCQ" | "TF" => {
                    if correct_ids.len() != 1 {
                        return false;
                    }
                    let chosen = student_ans
                        .get("choice_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    !chosen.is_empty() && chosen == correct_ids[0]
                }
                "MCQ" => {
                    if correct_ids.is_empty() {
                        return false;
                    }
                    let chosen_ids: Vec<String> = student_ans
                        .get("choice_ids")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                .collect()
                        })
                        .unwrap_or_else(Vec::new);
                    let correct_set: std::collections::HashSet<String> =
                        correct_ids.iter().cloned().collect();
                    let chosen_set: std::collections::HashSet<String> =
                        chosen_ids.into_iter().collect();
                    !chosen_set.is_empty() && chosen_set == correct_set
                }
                "ORD" => {
                    if correct_ids.is_empty() {
                        return false;
                    }
                    let student_ids: Vec<String> = student_ans
                        .get("ordered_ids")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                .collect()
                        })
                        .unwrap_or_else(Vec::new);
                    correct_ids == student_ids
                }
                "SHORT" => {
                    let correct_obj =
                        serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
                    let accepted_answers: Vec<String> = correct_obj
                        .get("short_accepted_answers")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                .collect()
                        })
                        .unwrap_or_else(Vec::new);
                    let case_sensitive = correct_obj
                        .get("short_case_sensitive")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let trim_whitespace = correct_obj
                        .get("short_trim_whitespace")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);

                    let student_text = student_ans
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
                    let correct_obj =
                        serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
                    let empty_correct_pairs = vec![];
                    let correct_pairs = correct_obj
                        .get("match_pairs")
                        .and_then(|v| v.as_array())
                        .unwrap_or(&empty_correct_pairs);
                    let empty_student_pairs = vec![];
                    let student_pairs = student_ans
                        .get("pairs")
                        .and_then(|v| v.as_array())
                        .unwrap_or(&empty_student_pairs);

                    if correct_pairs.is_empty() || correct_pairs.len() != student_pairs.len() {
                        return false;
                    }

                    correct_pairs.iter().all(|cp| {
                        let left_id = cp.get("left_id").and_then(|v| v.as_str()).unwrap_or("");
                        let right_id = cp.get("right_id").and_then(|v| v.as_str()).unwrap_or("");
                        student_pairs.iter().any(|sp| {
                            sp.get("left_id").and_then(|v| v.as_str()).unwrap_or("") == left_id
                                && sp.get("right_id").and_then(|v| v.as_str()).unwrap_or("")
                                    == right_id
                        })
                    })
                }
                "FILL" => {
                    let correct_obj =
                        serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
                    let empty_correct_blanks = vec![];
                    let correct_blanks = correct_obj
                        .get("fill_blanks")
                        .and_then(|v| v.as_array())
                        .unwrap_or(&empty_correct_blanks);
                    let empty_student_blanks = vec![];
                    let student_blanks = student_ans
                        .get("blanks")
                        .and_then(|v| v.as_array())
                        .unwrap_or(&empty_student_blanks);

                    if correct_blanks.is_empty() || correct_blanks.len() != student_blanks.len() {
                        return false;
                    }

                    correct_blanks
                        .iter()
                        .enumerate()
                        .all(|(idx, correct_blank)| {
                            let accepted_answers: Vec<String> = correct_blank
                                .get("accepted_answers")
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                        .collect()
                                })
                                .unwrap_or_else(Vec::new);
                            let case_sensitive = correct_blank
                                .get("case_sensitive")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);

                            if let Some(student_blank) = student_blanks.get(idx) {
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
                "NUMERIC" => {
                    let correct_obj =
                        serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
                    let correct_value = correct_obj
                        .get("numeric_value")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let tolerance = correct_obj
                        .get("numeric_tolerance")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let tolerance_type = correct_obj
                        .get("numeric_tolerance_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Absolute");

                    let student_value = student_ans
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
        };

    // Build per-question analytics
    let mut questions: Vec<QuestionAnalytics> = Vec::new();
    for (idx, (qid, qtype, stem, choices_json, answer_json, weight)) in qmeta.iter().enumerate() {
        let qidx = idx as i64;
        let choices_v: Vec<Value> = serde_json::from_str(choices_json).unwrap_or_default();
        let mut choices: Vec<ChoiceStat> = Vec::new();
        for ch in choices_v.iter() {
            let id = ch
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let label = ch
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let selected = *answer_counts.get(&(qidx, id.clone())).unwrap_or(&0);
            choices.push(ChoiceStat {
                id,
                label,
                selected,
            });
        }

        let correct_v: Value = serde_json::from_str(answer_json).unwrap_or(json!({}));
        let correct_ids = parse_correct_ids(qtype, answer_json);

        let mut wrong_count: i64 = 0;
        for (aid, _s, _e) in attempts.iter() {
            let ans = answers_by_attempt
                .get(aid)
                .and_then(|m| m.get(&qidx))
                .cloned()
                .unwrap_or(json!({}));
            if !is_correct(qtype, &correct_ids, &ans, answer_json) {
                wrong_count += 1;
            }
        }
        let total_count = sealed_count;
        let wrong_rate_x10: i64 = if total_count > 0 {
            (wrong_count * 1000) / total_count
        } else {
            0
        };

        // Most common wrong choice (only meaningful for single-choice types)
        let most_common_wrong_choice_id: Option<String> =
            if (qtype == "SCQ" || qtype == "TF") && correct_ids.len() == 1 {
                let correct_id = &correct_ids[0];
                let mut best: Option<(String, i64)> = None;
                for ch in choices.iter() {
                    if ch.id == *correct_id {
                        continue;
                    }
                    let c = ch.selected;
                    if c > 0 && best.as_ref().map(|(_id, bc)| c > *bc).unwrap_or(true) {
                        best = Some((ch.id.clone(), c));
                    }
                }
                best.map(|(id, _c)| id)
            } else {
                None
            };

        let mut qdurs: Vec<i64> = if idx < per_q_durations.len() {
            per_q_durations[idx].clone()
        } else {
            Vec::new()
        };
        qdurs.sort();
        let timing = TimingStats {
            count: qdurs.len(),
            p50_ms: quantile_ms(&qdurs, 0.50),
            p95_ms: quantile_ms(&qdurs, 0.95),
            p99_ms: quantile_ms(&qdurs, 0.99),
        };

        questions.push(QuestionAnalytics {
            question_index: qidx,
            question_id: qid.clone(),
            qtype: qtype.clone(),
            stem: stem.clone(),
            weight_milli: *weight,
            correct: correct_v,
            choices,
            total_count,
            wrong_count,
            wrong_rate_x10,
            most_common_wrong_choice_id,
            timing,
        });
    }

    Ok(Json(AnalyticsResponse {
        exam_version_id,
        sealed_count,
        cohort_id,
        run_id,
        timing_total,
        questions,
    }))
}

#[derive(Debug, Serialize)]
pub struct RegradeResponse {
    pub run_id: String,
    pub revision_id: i64,
    pub attempts_regraded: i64,
    pub started_at_ms: i64,
    pub finished_at_ms: i64,
}

pub async fn post_regrade(
    State(state): State<crate::state::AppState>,
    headers: axum::http::HeaderMap,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<RegradeResponse>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    if let Some(link_id) = crate::access_links::consume_if_present(
        &state,
        &mut conn,
        &headers,
        &exam_version_id,
        crate::access_links::Audience::Grader,
        ctx.user_id,
    )? {
        tracing::info!(%link_id, exam_version_id = %exam_version_id, "exam access link consumed (grader)");
    }

    // next revision id for this exam_version (global)
    let next_rev: i64 = conn
        .query_row(
            r#"SELECT COALESCE(MAX(g.revision_id),0)+1
               FROM attempt_grades g
               JOIN attempts a ON a.attempt_id = g.attempt_id
               WHERE a.exam_version_id=?1"#,
            params![&exam_version_id],
            |r| r.get::<_, i64>(0),
        )
        .map_err(internal_err)?;

    let run_id = format!("regrade_{}", Uuid::new_v4());
    let started = now_ms();

    let tx = conn.transaction().map_err(internal_err)?;

    // enumerate sealed attempts
    let mut stmt = tx
        .prepare("SELECT attempt_id FROM attempts WHERE exam_version_id=?1 AND state IN ('SEALED','AUTO_SEALED')")
        .map_err(internal_err)?;
    let rows = stmt
        .query_map(params![&exam_version_id], |r| r.get::<_, String>(0))
        .map_err(internal_err)?;

    let mut count: i64 = 0;
    for row in rows {
        let attempt_id = row.map_err(internal_err)?;
        let _ = crate::exam::compute_and_store_grade(
            &tx,
            &exam_version_id,
            &attempt_id,
            next_rev,
            "grade_algo_v1",
        );
        let _ = tx.execute(
            "UPDATE attempts SET current_grade_revision=?1 WHERE attempt_id=?2",
            params![next_rev, attempt_id],
        );
        count += 1;
    }

    let finished = now_ms();

    // regrade_runs bookkeeping
    let summary = json!({"attempts": count, "revision_id": next_rev}).to_string();
    tx.execute(
        "INSERT INTO regrade_runs(run_id, exam_version_id, revision_id, started_at_ms, finished_at_ms, status, summary_json) VALUES(?1,?2,?3,?4,?5,'DONE',?6)",
        params![run_id, exam_version_id, next_rev, started, finished, summary],
    )
    .map_err(internal_err)?;

    // audit
    let request_id = crate::middleware::request_id::get_current_request_id()
        .unwrap_or_else(|| "req_unknown".to_string());
    let _ = crate::audit::append_event(
        &tx,
        Some(&ctx),
        &request_id,
        "exam_version.regraded",
        Some("exam_version"),
        Some(&exam_version_id),
        &json!({"run_id": run_id, "revision_id": next_rev}).to_string(),
    );
    drop(stmt);
    tx.commit().map_err(internal_err)?;

    Ok(Json(RegradeResponse {
        run_id,
        revision_id: next_rev,
        attempts_regraded: count,
        started_at_ms: started,
        finished_at_ms: finished,
    }))
}

// --- helpers ---

fn quantile_ms(sorted: &[i64], q: f64) -> Option<i64> {
    if sorted.is_empty() {
        return None;
    }
    let n = sorted.len() as f64;
    let idx = ((n - 1.0) * q).round() as usize;
    Some(sorted[idx.min(sorted.len() - 1)])
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
}

#[derive(Serialize)]
struct EvidenceAttemptJson {
    attempt_id: String,
    exam_version_id: String,
    user_id: i64,
    state: String,
    started_at_ms: Option<i64>,
    sealed_at_ms: Option<i64>,
    sealed_reason: Option<String>,
    score_total_milli: Option<i64>,
    score_max_milli: Option<i64>,
    percent_x10: Option<i64>,
}

fn scrub_value(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.remove("correct");
            map.remove("explanation");
            map.remove("solution");
            map.remove("answers");
            map.remove("answer");
            for (_k, vv) in map.iter_mut() {
                scrub_value(vv);
            }
        }
        Value::Array(arr) => {
            for vv in arr.iter_mut() {
                scrub_value(vv);
            }
        }
        _ => {}
    }
}

async fn get_evidence_zip(
    State(state): State<crate::state::AppState>,
    headers: axum::http::HeaderMap,
    Path(attempt_id): Path<String>,
    ctx_opt: Option<Extension<AuthContext>>,
) -> Result<axum::response::Response, AppError> {
    use axum::http::{header, HeaderValue, StatusCode};
    use rusqlite::{params, OptionalExtension};

    let ctx = ctx_opt
        .ok_or_else(|| AppError::new(StatusCode::UNAUTHORIZED, "unauthorized", "Unauthorized."))?;

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let now = now_ms();

    // attempt core
    let attempt_row = conn
        .query_row(
            r#"SELECT attempt_id, exam_version_id, user_id, state, started_at_ms, sealed_at_ms, sealed_reason
               FROM attempts WHERE attempt_id=?1"#,
            params![&attempt_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

    let (
        attempt_id_db,
        exam_version_id,
        user_id,
        state_str,
        started_at_ms,
        sealed_at_ms,
        sealed_reason,
    ) = attempt_row;

    if let Some(link_id) = crate::access_links::consume_if_present(
        &state,
        &mut conn,
        &headers,
        &exam_version_id,
        crate::access_links::Audience::Grader,
        ctx.user_id,
    )? {
        tracing::info!(%link_id, exam_version_id = %exam_version_id, attempt_id = %attempt_id_db, "exam access link consumed (grader evidence.zip)");
    }

    // latest grade if exists
    let grade_opt = conn
        .query_row(
            r#"SELECT score_total_milli, score_max_milli, percent_x10
               FROM attempt_grades WHERE attempt_id=?1
               ORDER BY revision_id DESC LIMIT 1"#,
            params![&attempt_id_db],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (score_total_milli, score_max_milli, percent_x10) = match grade_opt {
        Some((a, b, c)) => (Some(a), Some(b), Some(c)),
        None => (None, None, None),
    };

    // receipt (decoded)
    let receipt_opt = conn
        .query_row(
            r#"SELECT kid, payload_b64, sig_b64, created_at_ms
               FROM attempt_seal_receipts WHERE attempt_id=?1"#,
            params![&attempt_id_db],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (receipt_json, receipt_sig_b64, receipt_kid) =
        if let Some((_kid, payload_b64, sig_b64, _created)) = receipt_opt {
            let bytes = crate::util::b64_std_decode(&payload_b64).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_receipt_payload",
                    "Invalid stored receipt payload.",
                )
            })?;
            let s = String::from_utf8(bytes).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_receipt_payload",
                    "Invalid stored receipt payload.",
                )
            })?;
            (Some(s), Some(sig_b64), Some(_kid))
        } else {
            (None, None, None)
        };

    // receipt verify
    let mut receipt_verify = json!({
        "ok": false,
        "reason": "missing_receipt"
    });
    if let (Some(ref rj), Some(ref sig), Some(ref kid)) =
        (&receipt_json, &receipt_sig_b64, &receipt_kid)
    {
        if let Some(vk) = state.verifying_key_for_kid(kid.as_str()) {
            match crate::crypto::verify_ed25519_b64(vk, rj.as_bytes(), sig) {
                Ok(()) => {
                    receipt_verify = json!({ "ok": true });
                }
                Err(e) => {
                    receipt_verify = json!({ "ok": false, "reason": format!("{}", e) });
                }
            }
        } else {
            tracing::warn!(kid = %kid, "receipt verify failed: unknown kid (missing from server keyring)");
            receipt_verify = json!({ "ok": false, "reason": "unknown_kid" });
        }
    }

    // audit events for this attempt (entity_id)
    let mut stmt = conn
        .prepare(
            r#"SELECT seq, event_id, ts_ms, actor_user_id, actor_role, request_id, action,
                      entity_type, entity_id, data_json, prev_hash, event_hash
               FROM audit_log
               WHERE entity_id=?1
               ORDER BY seq ASC"#,
        )
        .map_err(internal_err)?;

    let mut events_jsonl = String::new();
    let mut rows = stmt.query(params![&attempt_id_db]).map_err(internal_err)?;
    while let Some(r) = rows.next().map_err(internal_err)? {
        let data_json: String = r.get(9)?;
        let mut data_val: Value =
            serde_json::from_str(&data_json).unwrap_or(Value::String(data_json));
        scrub_value(&mut data_val);

        let prev_hash: Option<Vec<u8>> = r.get(10)?;
        let event_hash: Vec<u8> = r.get(11)?;
        let line = json!({
            "seq": r.get::<_, i64>(0)?,
            "event_id": r.get::<_, String>(1)?,
            "ts_ms": r.get::<_, i64>(2)?,
            "actor_user_id": r.get::<_, Option<i64>>(3)?,
            "actor_role": r.get::<_, Option<String>>(4)?,
            "request_id": r.get::<_, String>(5)?,
            "action": r.get::<_, String>(6)?,
            "entity_type": r.get::<_, Option<String>>(7)?,
            "entity_id": r.get::<_, Option<String>>(8)?,
            "data": data_val,
            "prev_hash_b64": prev_hash.map(|b| crate::util::b64_std_encode(&b)),
            "event_hash_b64": crate::util::b64_std_encode(&event_hash),
        });
        events_jsonl.push_str(&serde_json::to_string(&line).unwrap_or_else(|_| "{}".to_string()));
        events_jsonl.push('\n');
    }

    // audit chain head
    let head_opt: Option<Vec<u8>> = conn
        .query_row(
            "SELECT head_hash FROM audit_chain_state WHERE id=1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;

    let audit_chain_head = json!({
        "algo": "sha256_chain_v1",
        "exported_at_ms": now,
        "head_hash_b64": head_opt.as_ref().map(|b| crate::util::b64_std_encode(b)).unwrap_or_else(|| crate::util::b64_std_encode(&[0u8;32])),
    });

    let attempt_json = EvidenceAttemptJson {
        attempt_id: attempt_id_db.clone(),
        exam_version_id: exam_version_id.clone(),
        user_id,
        state: state_str,
        started_at_ms,
        sealed_at_ms,
        sealed_reason,
        score_total_milli,
        score_max_milli,
        percent_x10,
    };

    let server_info = json!({
        "server_version": env!("CARGO_PKG_VERSION"),
        "build_profile": if cfg!(debug_assertions) { "debug" } else { "release" },
        "exported_at_ms": now,
        "ed25519_kid": state.cfg.security.ed25519_kid,
        "receipt_kid": receipt_kid,
    });

    // Build ZIP in-memory
    let buf = std::io::Cursor::new(Vec::<u8>::new());
    let mut zip = ZipWriter::new(buf);
    let opts = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut add = |name: &str, content: &str| -> Result<(), AppError> {
        zip.start_file(name, opts).map_err(|_| {
            AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "zip_error", "ZIP error.")
        })?;
        zip.write_all(content.as_bytes()).map_err(|_| {
            AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "zip_error", "ZIP error.")
        })?;
        Ok(())
    };

    add(
        "attempt.json",
        &serde_json::to_string_pretty(&attempt_json).unwrap_or_else(|_| "{}".to_string()),
    )?;
    if let Some(rj) = receipt_json {
        add("receipt.json", &rj)?;
    } else {
        add("receipt.json", "{}")?;
    }
    add(
        "receipt_verify.json",
        &serde_json::to_string_pretty(&receipt_verify).unwrap_or_else(|_| "{}".to_string()),
    )?;
    add("audit_events.jsonl", &events_jsonl)?;
    add(
        "audit_chain_head.json",
        &serde_json::to_string_pretty(&audit_chain_head).unwrap_or_else(|_| "{}".to_string()),
    )?;
    add(
        "server_info.json",
        &serde_json::to_string_pretty(&server_info).unwrap_or_else(|_| "{}".to_string()),
    )?;

    let buf = zip
        .finish()
        .map_err(|_| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "zip_error", "ZIP error."))?;
    let bytes = buf.into_inner();

    let mut resp = axum::response::Response::new(boxed(Body::from(bytes)));
    *resp.status_mut() = StatusCode::OK;
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(resp)
}
