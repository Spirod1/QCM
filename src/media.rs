#![allow(dead_code)]

use crate::error::AppError;
use crate::models::AuthContext;
use crate::state::AppState;
use crate::util::now_ms;
use axum::extract::{Extension, Multipart, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::Json;
use axum::Router;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use uuid::Uuid;

const MAX_IMAGE_SIZE: usize = 10 * 1024 * 1024; // 10MB
const MAX_VIDEO_SIZE: usize = 100 * 1024 * 1024; // 100MB
const MAX_AUDIO_SIZE: usize = 20 * 1024 * 1024; // 20MB

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub media_id: String,
    pub filename: String,
    pub media_type: String,
    pub content_type: String,
    pub size: i64,
    pub url: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadResponse {
    pub media_id: String,
    pub url: String,
    pub media_type: String,
    pub size: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/media/upload", post(post_upload_media))
        .route("/media/:media_id", get(get_media))
        .route("/media/:media_id", delete(delete_media))
}

/// Determine media type from content type
fn get_media_type(content_type: &str) -> Option<&'static str> {
    if content_type.starts_with("image/") {
        Some("image")
    } else if content_type.starts_with("video/") {
        Some("video")
    } else if content_type.starts_with("audio/") {
        Some("audio")
    } else {
        None
    }
}

/// Get max size for media type
fn get_max_size(media_type: &str) -> usize {
    match media_type {
        "image" => MAX_IMAGE_SIZE,
        "video" => MAX_VIDEO_SIZE,
        "audio" => MAX_AUDIO_SIZE,
        _ => MAX_IMAGE_SIZE,
    }
}

/// POST /media/upload - Upload a media file
pub async fn post_upload_media(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthContext>,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, AppError> {
    // Process multipart form
    let mut file_data: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;
    let mut content_type: Option<String> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "MEDIA_INVALID_MULTIPART",
            "Données multipart invalides",
        )
        .with_details(serde_json::json!({
            "error": e.to_string(),
            "solution": "Vérifiez que le fichier est correctement encodé"
        }))
    })? {
        let field_name = field.name().unwrap_or("").to_string();

        if field_name == "file" {
            filename = field.file_name().map(|s| s.to_string());
            content_type = field.content_type().map(|s| s.to_string());

            let data = field.bytes().await.map_err(|e| {
                AppError::new(
                    StatusCode::BAD_REQUEST,
                    "MEDIA_READ_ERROR",
                    "Échec de lecture des données du fichier",
                )
                .with_details(serde_json::json!({
                    "error": e.to_string(),
                    "solution": "Réessayez l'upload du fichier"
                }))
            })?;

            file_data = Some(data.to_vec());
        }
    }

    // Validate file data
    let file_data = file_data.ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "MEDIA_NO_FILE",
            "Aucun fichier fourni",
        )
        .with_details(serde_json::json!({
            "solution": "Veuillez sélectionner un fichier à uploader"
        }))
    })?;

    let filename = filename.ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "MEDIA_NO_FILENAME",
            "Nom de fichier manquant",
        )
        .with_details(serde_json::json!({
            "solution": "Le fichier doit avoir un nom"
        }))
    })?;

    let content_type = content_type.ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "MEDIA_NO_CONTENT_TYPE",
            "Type de contenu manquant",
        )
        .with_details(serde_json::json!({
            "solution": "Le type de fichier n'a pas pu être détecté"
        }))
    })?;

    // Determine media type
    let media_type = get_media_type(&content_type).ok_or_else(|| {
        let supported_types =
            "Images (PNG, JPG, GIF, WebP, SVG), Vidéos (MP4, WebM, OGG), Audio (MP3, WAV, OGG)";
        AppError::new(
            StatusCode::BAD_REQUEST,
            "MEDIA_UNSUPPORTED",
            format!("Type de fichier non supporté: {}", content_type),
        )
        .with_details(serde_json::json!({
            "content_type": content_type,
            "supported_types": supported_types,
            "solution": format!("Utilisez un des formats supportés: {}", supported_types)
        }))
    })?;

    // Check file size
    let max_size = get_max_size(media_type);
    if file_data.len() > max_size {
        let size_mb = (file_data.len() as f64) / (1024.0 * 1024.0);
        let max_mb = (max_size as f64) / (1024.0 * 1024.0);

        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "MEDIA_TOO_LARGE",
            format!("Fichier trop volumineux: {:.1} MB", size_mb),
        )
        .with_details(serde_json::json!({
            "file_size_bytes": file_data.len(),
            "file_size_mb": format!("{:.1}", size_mb),
            "max_size_bytes": max_size,
            "max_size_mb": format!("{:.0}", max_mb),
            "media_type": media_type,
            "solution": format!("Taille maximum pour {}: {} MB", media_type, max_mb as i32)
        })));
    }

    // Generate media ID
    let media_id = Uuid::new_v4().to_string();

    // Create media directory if not exists
    let media_dir = PathBuf::from("data/media");
    fs::create_dir_all(&media_dir).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "dir_create_failed",
            format!("Failed to create media directory: {}", e),
        )
    })?;

    // Save file
    let file_extension = std::path::Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");

    let file_path = media_dir.join(format!("{}.{}", media_id, file_extension));

    let mut file = fs::File::create(&file_path).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "file_create_failed",
            format!("Failed to create file: {}", e),
        )
    })?;

    file.write_all(&file_data).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "file_write_failed",
            format!("Failed to write file: {}", e),
        )
    })?;

    // Store in database
    let conn = state.db.get().map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            format!("Database connection error: {}", e),
        )
    })?;

    conn.execute(
        "INSERT INTO media (media_id, filename, media_type, content_type, size, path, created_at_ms, created_by_user_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            &media_id,
            &filename,
            media_type,
            &content_type,
            file_data.len() as i64,
            file_path.to_string_lossy().as_ref(),
            now_ms(),
            auth.user_id,
        ],
    ).map_err(|e| {
        // Clean up file if database insert fails
        let _ = fs::remove_file(&file_path);
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_insert_failed", format!("Failed to save media record: {}", e))
    })?;

    Ok(Json(UploadResponse {
        media_id: media_id.clone(),
        url: format!("/media/{}", media_id),
        media_type: media_type.to_string(),
        size: file_data.len() as i64,
    }))
}

/// GET /media/:media_id - Retrieve a media file
pub async fn get_media(
    State(state): State<AppState>,
    Path(media_id): Path<String>,
) -> Result<Response, AppError> {
    let conn = state.db.get().map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            format!("Database connection error: {}", e),
        )
    })?;

    let row = conn
        .query_row(
            "SELECT filename, content_type, path FROM media WHERE media_id = ?1",
            params![&media_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                format!("Database query error: {}", e),
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Media not found"))?;

    let (filename, content_type, path) = row;

    // Read file
    let file_data = fs::read(&path).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "file_read_failed",
            format!("Failed to read file: {}", e),
        )
    })?;

    // Return file with appropriate headers
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        content_type
            .parse()
            .unwrap_or_else(|_| "application/octet-stream".parse().unwrap()),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!("inline; filename=\"{}\"", filename)
            .parse()
            .unwrap_or_else(|_| "inline".parse().unwrap()),
    );

    Ok((headers, file_data).into_response())
}

/// DELETE /media/:media_id - Delete a media file
pub async fn delete_media(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthContext>,
    Path(media_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let conn = state.db.get().map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            format!("Database connection error: {}", e),
        )
    })?;

    // Check if media exists and user has permission
    let row = conn
        .query_row(
            "SELECT path, created_by_user_id FROM media WHERE media_id = ?1",
            params![&media_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?)),
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                format!("Database query error: {}", e),
            )
        })?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Media not found"))?;

    let (path, created_by) = row;

    // Only allow deletion by creator or admin
    if let Some(creator_id) = created_by {
        if creator_id != auth.user_id && auth.role != crate::models::Role::Admin {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "forbidden",
                "You don't have permission to delete this media",
            ));
        }
    }

    // Delete file
    if let Err(e) = fs::remove_file(&path) {
        tracing::warn!("Failed to delete media file {}: {}", path, e);
    }

    // Delete database record
    conn.execute("DELETE FROM media WHERE media_id = ?1", params![&media_id])
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_delete_failed",
                format!("Failed to delete media record: {}", e),
            )
        })?;

    Ok(StatusCode::NO_CONTENT)
}
