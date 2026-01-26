use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    #[serde(default)]
    pub limits: LimitsConfig,
    pub db: DbConfig,
    pub security: SecurityConfig,
    pub exam: ExamConfig,
    pub training: TrainingConfig,
    #[serde(default)]
    pub overload: OverloadConfig,
    #[serde(default)]
    pub cdc: CdcConfig,
    #[serde(default)]
    pub rgpd: RgpdConfig,
    #[serde(default)]
    pub alerting: Option<crate::alerting::AlertConfig>,
    pub tls: Option<TlsConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub listen: String,
    pub public_dir: PathBuf,
    pub data_dir: PathBuf,
    pub base_url: String,
    pub request_body_max_bytes: usize,
    pub shutdown_grace_seconds: u64,

    #[serde(default = "default_freeze_file_path")]
    pub freeze_file_path: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LimitsConfig {
    /// Hard cap for ANY HTTP request body (bytes). Enforced via axum DefaultBodyLimit.
    #[serde(default = "default_limits_max_request_body_bytes")]
    pub max_request_body_bytes: usize,

    /// Maximum serialized pack manifest size (bytes).
    #[serde(default = "default_limits_max_manifest_bytes")]
    pub max_manifest_bytes: usize,

    /// Maximum number of answer deltas accepted per autosave request.
    #[serde(default = "default_limits_max_autosave_items")]
    pub max_autosave_items: usize,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            max_request_body_bytes: default_limits_max_request_body_bytes(),
            max_manifest_bytes: default_limits_max_manifest_bytes(),
            max_autosave_items: default_limits_max_autosave_items(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DbConfig {
    pub path: PathBuf,
    pub busy_timeout_ms: u64,
    pub journal_mode: String,
    pub synchronous: String,
    pub foreign_keys: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ed25519VerifyKeyCfg {
    pub kid: String,
    pub public_key_b64: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SecurityConfig {
    pub auth_mode: String, // "cookie" | "header"
    pub cookie_name: String,
    pub cookie_secure: bool,
    pub cookie_same_site: String, // Strict|Lax
    pub session_ttl_minutes: u64,
    pub csrf_header_name: String,
    pub require_origin: bool,
    pub root_secret_b64: String,
    pub ed25519_seed_b64: String,
    pub ed25519_kid: String,
    #[serde(default)]
    pub ed25519_verify_keys: Vec<Ed25519VerifyKeyCfg>,
    #[serde(default = "default_mfa_required_for_roles")]
    pub mfa_required_for_roles: Vec<String>,
    #[serde(default = "default_mfa_pre_session_ttl_minutes")]
    pub mfa_pre_session_ttl_minutes: u64,
    #[serde(default = "default_mfa_allow_disable")]
    pub mfa_allow_disable: bool,
    #[serde(default = "default_session_idle_minutes")]
    pub session_idle_minutes: u64,
    #[serde(default = "default_single_session_per_user")]
    pub single_session_per_user: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExamConfig {
    pub window_size: u32,
    pub heartbeat_interval_ms: u64,
    pub hb_timeout_ms: u64,
    pub server_offline_lock_ms: u64,
    pub flap_window_ms: u64,
    pub flap_budget_ms: u64,
    pub unlock_token_ttl_ms: u64,

    // Server-authoritative liveness (CDC)
    #[serde(default = "default_liveness_offline_continuous_ms")]
    pub liveness_offline_continuous_ms: u64,
    #[serde(default = "default_liveness_offline_budget_ms")]
    pub liveness_offline_budget_ms: u64,
    #[serde(default = "default_liveness_budget_window_ms")]
    pub liveness_budget_window_ms: u64,

    // Autosave durability: ensure at least one FULL-synced commit within this window.
    #[serde(default = "default_autosave_max_risk_ms")]
    pub autosave_max_risk_ms: u64,

    // Anti-triche / sanctions
    #[serde(default = "default_warn_threshold_1")]
    pub warn_threshold_1: u32,
    #[serde(default = "default_warn_threshold_2")]
    pub warn_threshold_2: u32,
    #[serde(default = "default_autosell_threshold")]
    pub autosell_threshold: u32,

    // Legacy (v1): kept for backward compatibility. If autosell_threshold is not set in TOML,
    // these defaults ensure existing configs continue to work.
    #[serde(default = "default_auto_seal_violations_max")]
    pub auto_seal_violations_max: u32,

    pub auto_seal_offline_continuous_ms: u64,
    pub randomize_questions_default: bool,
    pub max_run_per_tag: u32,
    pub score_visible_to_student_default: bool,

    // CDC §8: Intelligent spacing
    #[serde(default = "default_intelligent_spacing")]
    pub intelligent_spacing: bool,
    #[serde(default = "default_min_tag_spacing")]
    pub min_tag_spacing: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrainingConfig {
    pub public_decks_dir: PathBuf,
    pub personal_decks_enabled: bool,
    pub images_same_origin_only_default: bool,
    pub image_allowlist_hosts: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OverloadConfig {
    /// Enable/disable admission control (server-side degraded mode).
    #[serde(default = "default_overload_enabled")]
    pub enabled: bool,

    /// Hard cap on total in-flight requests (critical + non-critical).
    /// When exceeded, server enters degraded mode (non-critical requests are rejected first).
    #[serde(default = "default_overload_max_inflight_total")]
    pub max_inflight_total: usize,

    /// Cap on non-critical in-flight requests. Over the cap, non-critical requests are rejected with 503.
    #[serde(default = "default_overload_max_inflight_non_critical")]
    pub max_inflight_non_critical: usize,

    /// Retry-After seconds for rejected non-critical requests.
    #[serde(default = "default_overload_retry_after_seconds")]
    pub degraded_retry_after_seconds: u64,

    /// Degraded-mode hysteresis window (avoid flapping).
    #[serde(default = "default_overload_hysteresis_ms")]
    pub hysteresis_ms: u64,

    /// Optional signal: autosave group-commit queue depth beyond which degraded mode is forced.
    #[serde(default = "default_overload_autosave_gc_queue_depth_degraded")]
    pub autosave_gc_queue_depth_degraded: i64,
}

impl Default for OverloadConfig {
    fn default() -> Self {
        Self {
            enabled: default_overload_enabled(),
            max_inflight_total: default_overload_max_inflight_total(),
            max_inflight_non_critical: default_overload_max_inflight_non_critical(),
            degraded_retry_after_seconds: default_overload_retry_after_seconds(),
            hysteresis_ms: default_overload_hysteresis_ms(),
            autosave_gc_queue_depth_degraded: default_overload_autosave_gc_queue_depth_degraded(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct TlsConfig {
    pub enable: bool,
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
}

// --- CDC Spec Lock (Step16) -------------------------------------------------
// This section makes CDC requirements executable via config, while preserving
// existing behavior by default (client/server fallbacks remain unchanged).

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CdcConfig {
    /// dev | staging | prod
    pub environment: String,
    pub durability: CdcDurabilityConfig,
    pub runtime: CdcRuntimeConfig,
    pub slo: CdcSloConfig,
}

impl Default for CdcConfig {
    fn default() -> Self {
        Self {
            environment: default_cdc_environment(),
            durability: CdcDurabilityConfig::default(),
            runtime: CdcRuntimeConfig::default(),
            slo: CdcSloConfig::default(),
        }
    }
}

fn default_cdc_environment() -> String {
    "dev".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CdcDurabilityConfig {
    /// CDC invariant: seal ACK implies durable write.
    pub seal_ack_requires_durable: bool,
    /// Default true to preserve "ACK => durable" behavior for autosave.
    pub autosave_ack_requires_durable: bool,
    /// "none" | "batch" | "immediate"
    pub heartbeat_durable_mode: String,
    /// Used only when heartbeat_durable_mode == "batch".
    pub heartbeat_flush_interval_ms: u64,

    /// Step26: group-commit autosave writes in a single transaction.
    pub autosave_group_commit_enabled: bool,
    /// Window (ms) to collect autosaves into a batch when group commit is enabled.
    pub autosave_group_commit_window_ms: u64,
    /// Safety cap: maximum autosaves in a single batch transaction.
    pub autosave_group_commit_max_batch: u64,
    /// Backpressure cap: maximum queued autosave jobs.
    pub autosave_group_commit_max_queue: u64,
}

impl Default for CdcDurabilityConfig {
    fn default() -> Self {
        Self {
            seal_ack_requires_durable: true,
            autosave_ack_requires_durable: true,
            heartbeat_durable_mode: "immediate".to_string(),
            heartbeat_flush_interval_ms: 10_000,
            autosave_group_commit_enabled: false,
            autosave_group_commit_window_ms: 15,
            autosave_group_commit_max_batch: 200,
            autosave_group_commit_max_queue: 5_000,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CdcRuntimeConfig {
    /// Client heartbeat tick interval (ms). Default matches existing client behavior.
    pub heartbeat_interval_ms: u64,
    /// Client request timeout / offline grace (ms). Default matches existing client behavior.
    pub offline_grace_ms: u64,
    /// Optional mirror for client display. Server enforcement remains server.request_body_max_bytes.
    pub max_request_body_bytes: Option<u64>,
    /// Payload budget for encrypted pack (docs/contract only in Step16).
    pub max_pack_bytes: Option<u64>,
}

impl Default for CdcRuntimeConfig {
    fn default() -> Self {
        Self {
            heartbeat_interval_ms: 1_000,
            offline_grace_ms: 10_000,
            max_request_body_bytes: None,
            max_pack_bytes: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CdcSloConfig {
    pub target_p95_ms_exam_heartbeat: u64,
    pub target_p95_ms_exam_autosave: u64,
    pub target_p95_ms_exam_seal: u64,
    pub target_p99_ms_exam_any: u64,
    pub max_5xx_rate: f64,
}

impl Default for CdcSloConfig {
    fn default() -> Self {
        Self {
            target_p95_ms_exam_heartbeat: 30,
            target_p95_ms_exam_autosave: 100,
            target_p95_ms_exam_seal: 150,
            target_p99_ms_exam_any: 220,
            max_5xx_rate: 0.001,
        }
    }
}

// --- RGPD opérationnel (Step20) ----------------------------------------------
// Minimal, executable GDPR/RGPD controls (retention + CLI ops), without changing
// existing runtime behavior when the section is absent.

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RgpdConfig {
    /// Retention for attempts (purge CLI). Default 365 days.
    pub retention_attempts_days: u64,
    /// Retention for audit. Note: v1 keeps audit_log append-only (see docs/rgpd.md).
    pub retention_audit_days: u64,

    pub allow_pseudonymization: bool,
    /// HARD DELETE must be explicitly enabled.
    pub hard_delete_enabled: bool,

    /// Export minimization: include attempt events only when explicitly enabled.
    pub export_include_attempt_events: bool,
    /// Seal receipts are academic proofs; included by default.
    pub export_include_seal_receipts: bool,

    /// Purge only SEALED/AUTO_SEALED attempts (avoid active attempts).
    pub purge_only_sealed_attempts: bool,
}

impl Default for RgpdConfig {
    fn default() -> Self {
        Self {
            retention_attempts_days: 365,
            retention_audit_days: 365,
            allow_pseudonymization: true,
            hard_delete_enabled: false,
            export_include_attempt_events: false,
            export_include_seal_receipts: true,
            purge_only_sealed_attempts: true,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let raw =
            fs::read_to_string(path).with_context(|| format!("read config: {}", path.display()))?;
        let cfg: Config = toml::from_str(&raw).context("parse config TOML")?;
        Ok(cfg)
    }

    /// Base origin used for strict Origin checks.
    /// v1 expects server.base_url to be just an origin (no path).
    pub fn base_origin(&self) -> &str {
        self.server.base_url.as_str()
    }

    pub fn data_dir(&self) -> PathBuf {
        self.server.data_dir.clone()
    }
}

fn default_autosave_max_risk_ms() -> u64 {
    // Upper bound of the "risk window" (in ms) used by the client autosave logic.
    15_000
}

fn default_warn_threshold_1() -> u32 {
    3
}

fn default_warn_threshold_2() -> u32 {
    6
}

fn default_autosell_threshold() -> u32 {
    12
}

fn default_auto_seal_violations_max() -> u32 {
    3
}

fn default_liveness_offline_continuous_ms() -> u64 {
    12_000
}
fn default_liveness_offline_budget_ms() -> u64 {
    20_000
}
fn default_liveness_budget_window_ms() -> u64 {
    60_000
}

// Limits / budgets defaults (Step31)
fn default_limits_max_request_body_bytes() -> usize {
    104_857_600
} // 100 MiB (to support video uploads)
fn default_limits_max_manifest_bytes() -> usize {
    250_000
}
fn default_limits_max_autosave_items() -> usize {
    200
}

// Overload / admission control defaults (Step29)
fn default_overload_enabled() -> bool {
    true
}
fn default_overload_max_inflight_total() -> usize {
    512
}
fn default_overload_max_inflight_non_critical() -> usize {
    32
}
fn default_overload_retry_after_seconds() -> u64 {
    1
}
fn default_overload_hysteresis_ms() -> u64 {
    1500
}
fn default_overload_autosave_gc_queue_depth_degraded() -> i64 {
    500
}

fn default_freeze_file_path() -> PathBuf {
    PathBuf::from("var/run/qcm_exam.freeze")
}

// Randomization defaults (CDC §8)
fn default_intelligent_spacing() -> bool {
    true
}
fn default_min_tag_spacing() -> usize {
    3
}

// Security hardening defaults (CDC Step22)
fn default_mfa_required_for_roles() -> Vec<String> {
    vec!["admin".to_string(), "grader".to_string()]
}
fn default_mfa_pre_session_ttl_minutes() -> u64 {
    5
}
fn default_mfa_allow_disable() -> bool {
    false
}
fn default_session_idle_minutes() -> u64 {
    30
}
fn default_single_session_per_user() -> bool {
    true
}
