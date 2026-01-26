use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Grader,
    Student,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Grader => "grader",
            Role::Student => "student",
        }
    }
}

pub fn get_visible_tabs(role: &Role) -> Vec<String> {
    match role {
        Role::Student => vec!["exams".into(), "training".into()],
        Role::Grader => vec!["exams".into(), "training".into(), "grading".into()],
        Role::Admin => vec![
            "exams".into(),
            "training".into(),
            "admin".into(),
            "alerts".into(),
            "users".into(),
        ],
    }
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: i64,
    pub username: String,
    pub role: Role,
    pub mfa_enabled: bool,
    pub csrf_token: String,
    pub user_storage_ns: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaSetupResponse {
    pub username: String,
    pub otpauth_uri: String,
    pub secret: String,
    pub qr_svg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaConfirmRequest {
    pub otp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaVerifyRequest {
    #[serde(default)]
    pub otp: Option<String>,
    #[serde(default)]
    pub backup_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoginResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csrf_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_token: Option<String>,
    pub role: String,
    /// When present, login is not complete and the client must continue the MFA flow.
    /// Values: "setup" | "verify"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfa_next: Option<String>,
    /// Present only for MFA setup confirmation (display once).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfa_backup_codes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OkResponse {
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupStatus {
    pub needs_setup: bool,
    pub message: String,
}

/// Request body for first-time admin setup
/// Changed from email to username since SMTP is not configured initially
#[derive(Debug, Clone, Deserialize)]
pub struct SetupAdminRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MeResponse {
    pub username: String,
    pub role: String,
    pub user_storage_ns: String,
    pub visible_tabs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ed25519PublicKeyEntry {
    pub kid: String,
    pub public_key_b64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicKeysResponse {
    pub ed25519_kid: String,
    pub ed25519_public_key_b64: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ed25519_keyring: Option<Vec<Ed25519PublicKeyEntry>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamDraftV1 {
    pub schema: String, // "exam_draft_v1"
    pub title: String,
    pub duration_ms: i64,
    pub question_order_random: bool,
    #[serde(default)]
    pub score_visible_to_student: bool,
    pub questions: Vec<ExamDraftQuestionV1>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamDraftQuestionV1 {
    #[serde(rename = "type")]
    pub qtype: String, // SCQ|MCQ|TF
    pub stem: String,
    pub choices: Vec<ExamDraftChoiceV1>,
    pub answer: Value,
    #[serde(default)]
    pub explanation: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub weight_milli: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamDraftChoiceV1 {
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExamVersionSummary {
    pub exam_version_id: String,
    pub title: String,
    pub state: String,
    pub duration_ms: i64,
    pub question_count: i64,
    pub incident_mode: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PreopenRequest {
    pub username: Option<String>, // not used; auth required
}

#[derive(Debug, Clone, Serialize)]
pub struct PreopenResponse {
    pub exam_version_id: String,
    pub attempt_id: String,
    pub pack_url: String,
    pub window_size: u32,
    pub duration_ms: i64,
    pub score_visible_to_student: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReadyRequest {
    pub attempt_id: String,
    pub client_now_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientRuntimeConfig {
    pub heartbeat_interval_ms: u64,
    pub offline_grace_ms: u64,
    pub max_request_body_bytes: u64,
    pub environment: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReadyResponse {
    pub attempt_id: String,
    pub writer_token: String,
    pub heartbeat_secret_b64: String,
    pub server_now_ms: i64,
    pub started_at_ms: i64,
    pub duration_ms: i64,
    pub server_time_offset_ms: i64,
    pub window_size: u32,
    pub max_progress: i64,
    pub initial_unlock_token: UnlockTokenV1,
    pub public_keys: PublicKeysResponse,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_runtime: Option<ClientRuntimeConfig>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusResponse {
    pub attempt_id: String,
    pub state: String,
    pub server_now_ms: i64,
    pub started_at_ms: Option<i64>,
    pub duration_ms: i64,
    pub remaining_ms: i64,
    pub max_progress: i64,
    pub last_server_ack_seq: i64,
    pub violations: i64,
    pub sealed_at_ms: Option<i64>,
    pub sealed_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnlockWindowRequest {
    pub attempt_id: String,
    pub want_idx: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockWindowResponse {
    pub attempt_id: String,
    pub current_idx: i64,
    pub max_progress_idx: i64,
    pub window: WindowRange,
    pub unlock: UnlockGrant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowRange {
    #[serde(rename = "from")]
    pub from_idx: i64,
    #[serde(rename = "to")]
    pub to_idx: i64,
    pub n: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockGrant {
    pub grant_id: String,
    pub expires_at_ms: i64,
    pub items: Vec<UnlockGrantItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockGrantItem {
    pub idx: i64,
    pub key_material_b64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExamItemResponse {
    pub idx: i64,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub aad_id: String,
    pub server_now_ms: i64,
}

#[derive(Debug, Deserialize)]
pub struct HeartbeatRequest {
    pub attempt_id: String,
    pub seq: u64,
    pub client_now_ms: i64,
    pub visible_q_index: i64,
    pub window_index: i64,
    pub violations_local: i64,
    pub payload_hash_b64: String,
    pub hmac_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatResponse {
    pub ok: bool,
    pub server_now_ms: i64,
    pub last_server_ack_seq: u64,
    pub server_lockdown: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AutosaveRequest {
    pub attempt_id: String,
    pub client_seq: u64,
    pub client_now_ms: i64,
    pub hmac_b64: String,
    pub answers: Vec<AnswerDeltaV1>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnswerDeltaV1 {
    pub question_index: i64,
    pub answer: Value, // {"kind":"SCQ","choice_id":"..."} | {"kind":"MCQ","choice_ids":[...]} | {"kind":"TF","value":true}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutosaveResponse {
    pub attempt_id: String,
    pub last_server_ack_seq: u64,
    pub server_now_ms: i64,
    pub request_id: String,
}

#[derive(Debug, Deserialize)]
pub struct EventRequest {
    pub attempt_id: String,
    pub seq: u64,
    pub hmac_b64: String,
    pub event_type: String,
    pub event_ts_ms: i64,
    pub meta: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct EventResponse {
    pub ok: bool,
    pub server_now_ms: i64,
    pub violations: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    pub sealed: bool,
    pub state: String,
    pub request_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealRequest {
    pub attempt_id: String,
    pub client_seq: u64,
    pub hmac_b64: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealResponse {
    pub receipt_json: String,
    pub receipt_sig_b64: String,
    pub kid: String,
    pub score_visible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_milli: Option<i64>,
    pub request_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptV1 {
    pub schema: String, // "receipt_v1"
    pub attempt_id: String,
    pub exam_version_id: String,
    pub user_id: i64,
    pub sealed_at_ms: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_milli: Option<i64>,
    pub pack_sha256_b64: String,
    pub random_seed_commitment: String,
    pub audit_chain_head: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScorePublic {
    pub score_total: i64,
    pub score_max: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SealReceiptEnvelopeV1 {
    pub receipt_v: i64,
    pub kid: String,
    pub payload_b64: String,
    pub sig_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealReceiptStudentPayloadV1 {
    pub receipt_version: i64,
    pub receipt_id: String,
    pub attempt_id: String,
    pub exam_version_id: String,
    pub sealed_at_ms: i64,
    pub sealed_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockTokenPayloadV1 {
    pub token_version: i64,
    pub attempt_id: String,
    pub exam_version_id: String,
    pub window_index: i64,
    pub issued_at_ms: i64,
    pub expires_at_ms: i64,
    pub max_progress: i64,
    pub window_key_b64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnlockTokenV1 {
    pub token_v: i64,
    pub kid: String,
    pub payload_b64: String,
    pub sig_b64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WsServerMsg {
    #[serde(rename = "type")]
    pub typ: String,
    pub data: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WsClientMsg {
    #[serde(rename = "type")]
    pub typ: String,
    pub data: Value,
}
