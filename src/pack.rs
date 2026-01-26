use crate::crypto::{
    derive_attempt_key, derive_block_key, derive_exam_version_key, derive_window_key, sha256_b64,
};
use crate::error::AppError;
use crate::util::now_ms;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use rand_core::{OsRng, RngCore};
use rusqlite::params;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::Path;

const MAGIC: &[u8; 8] = b"EXPKv1\0\0";
const PACK_VERSION: u16 = 1;

#[derive(Debug, Serialize)]
struct ManifestV1 {
    schema: &'static str,
    exam_version_id: String,
    attempt_id: String,
    created_at_ms: i64,
    window_size: u32,
    questions_count: usize,
    blocks: Vec<BlockMetaV1>,
}

#[derive(Debug, Serialize)]
struct BlockMetaV1 {
    block_index: i64,
    question_id: String,
    qtype: String,
    tags: Vec<String>,
    choices_count: usize,
}

#[derive(Debug, Serialize)]
struct QuestionBlockV1 {
    schema: &'static str,
    question_index: i64,
    question_id: String,
    qtype: String,
    stem: String,
    choices: Vec<ChoiceV1>,
    weight_milli: i64,
}

#[derive(Debug, Clone, Serialize)]
struct ChoiceV1 {
    id: String,
    label: String,
}

fn aad_bytes(exam_version_id: &str, attempt_id: &str, block_index: i64) -> Vec<u8> {
    // Stable AAD to prevent substitution across exams/attempts/blocks.
    format!(
        "EXPK|v=1|exam_version_id={}|attempt_id={}|block_index={}|schema_hash=question_block_v1",
        exam_version_id, attempt_id, block_index
    )
    .into_bytes()
}

pub fn build_attempt_pack(
    state: &crate::state::AppState,
    exam_version_id: &str,
    attempt_id: &str,
    attempt_seed: &[u8; 32],
    question_order_json: &str,
    choice_order_json: &str,
    out_path: &Path,
) -> Result<String, AppError> {
    // Parse order definitions (created at attempt creation).
    let q_order: Vec<String> = serde_json::from_str(question_order_json).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Internal error.",
        )
    })?;
    let choice_order_map: serde_json::Map<String, Value> = serde_json::from_str(choice_order_json)
        .map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;

    let exam_version_key =
        derive_exam_version_key(&state.root_secret, exam_version_id).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;
    let attempt_key =
        derive_attempt_key(&exam_version_key, attempt_id, attempt_seed).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;

    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Internal error.",
        )
    })?;

    // Fetch all questions for exam_version into a map
    let mut stmt = conn
        .prepare(
            "SELECT question_id, qtype, stem, choices_json, tags_json, weight_milli
             FROM questions WHERE exam_version_id=?1",
        )
        .map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;
    let rows = stmt
        .query_map(params![exam_version_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })
        .map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;

    let mut qmap = std::collections::HashMap::new();
    for row in rows {
        let (qid, qtype, stem, choices_json, tags_json, weight_milli) = row.map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;
        qmap.insert(qid, (qtype, stem, choices_json, tags_json, weight_milli));
    }

    let window_size = state.cfg.exam.window_size;
    let mut blocks: Vec<(Vec<u8>, Vec<u8>)> = Vec::with_capacity(q_order.len());
    let mut meta: Vec<BlockMetaV1> = Vec::with_capacity(q_order.len());

    for (idx, qid) in q_order.iter().enumerate() {
        let (qtype, stem, choices_json, tags_json, weight_milli) = qmap
            .get(qid)
            .ok_or_else(|| {
                AppError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Missing question in DB.",
                )
            })?
            .clone();

        // Parse choices and apply per-attempt order
        let mut choices: Vec<ChoiceV1> = {
            let raw: Vec<Value> = serde_json::from_str(&choices_json).map_err(|_| {
                AppError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Internal error.",
                )
            })?;
            raw.into_iter()
                .filter_map(|v| {
                    Some(ChoiceV1 {
                        id: v.get("id")?.as_str()?.to_string(),
                        label: v.get("label")?.as_str()?.to_string(),
                    })
                })
                .collect()
        };

        if let Some(order_v) = choice_order_map.get(qid) {
            if let Some(arr) = order_v.as_array() {
                let mut by_id = std::collections::HashMap::new();
                for c in choices.into_iter() {
                    by_id.insert(c.id.clone(), c);
                }
                let mut reordered = Vec::new();
                for cid_v in arr {
                    if let Some(cid) = cid_v.as_str() {
                        if let Some(c) = by_id.remove(cid) {
                            reordered.push(c);
                        }
                    }
                }
                // Append any missing (shouldn't happen)
                for (_k, v) in by_id.into_iter() {
                    reordered.push(v);
                }
                choices = reordered;
            }
        }

        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_else(|_| Vec::new());

        let block = QuestionBlockV1 {
            schema: "question_block_v1",
            question_index: idx as i64,
            question_id: qid.clone(),
            qtype: qtype.clone(),
            stem: stem.clone(),
            choices: choices.clone(),
            weight_milli,
        };
        let plaintext = serde_json::to_vec(&block).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;

        let window_index = idx as i64; // sliding-window per-item keys (CDC)
        let window_key = derive_window_key(&attempt_key, window_index).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;
        let block_key = derive_block_key(&window_key, idx as i64).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;

        let cipher = Aes256Gcm::new_from_slice(&block_key).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal error.",
            )
        })?;

        let mut nonce_bytes = [0u8; 12];
        {
            let mut rng = OsRng;
            rng.fill_bytes(&mut nonce_bytes);
        }
        let nonce = Nonce::from_slice(&nonce_bytes);

        let aad = aad_bytes(exam_version_id, attempt_id, idx as i64);
        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: &plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| {
                AppError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Encrypt failed.",
                )
            })?;

        blocks.push((nonce_bytes.to_vec(), ciphertext));

        meta.push(BlockMetaV1 {
            block_index: idx as i64,
            question_id: qid.clone(),
            qtype,
            tags,
            choices_count: choices.len(),
        });
    }

    let manifest = ManifestV1 {
        schema: "expk_manifest_v1",
        exam_version_id: exam_version_id.to_string(),
        attempt_id: attempt_id.to_string(),
        created_at_ms: now_ms(),
        window_size,
        questions_count: q_order.len(),
        blocks: meta,
    };
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Internal error.",
        )
    })?;
    if manifest_bytes.len() > state.cfg.limits.max_manifest_bytes {
        return Err(AppError::new(
            axum::http::StatusCode::PAYLOAD_TOO_LARGE,
            "manifest_too_large",
            "Manifest too large.",
        ));
    }
    // Write file
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut f = fs::File::create(out_path).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Cannot create pack file.",
        )
    })?;

    // Header
    f.write_all(MAGIC).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Write failed.",
        )
    })?;
    f.write_all(&PACK_VERSION.to_le_bytes()).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Write failed.",
        )
    })?;
    f.write_all(&0u16.to_le_bytes()).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Write failed.",
        )
    })?;
    f.write_all(&(manifest_bytes.len() as u32).to_le_bytes())
        .map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Write failed.",
            )
        })?;
    f.write_all(&(blocks.len() as u32).to_le_bytes())
        .map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Write failed.",
            )
        })?;
    f.write_all(&manifest_bytes).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Write failed.",
        )
    })?;

    for (nonce, ct) in blocks.into_iter() {
        f.write_all(&nonce).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Write failed.",
            )
        })?;
        f.write_all(&(ct.len() as u32).to_le_bytes()).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Write failed.",
            )
        })?;
        f.write_all(&ct).map_err(|_| {
            AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Write failed.",
            )
        })?;
    }

    let bytes = fs::read(out_path).map_err(|_| {
        AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Read failed.",
        )
    })?;
    Ok(sha256_b64(&bytes))
}
