use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{error, info};

// ========================
// Configuration Structures
// ========================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertConfig {
    pub enabled: bool,
    #[serde(default)]
    pub channels: Vec<AlertChannel>,
    #[serde(default)]
    pub thresholds: AlertThresholds,
    #[serde(default = "default_cooldown_ms")]
    pub cooldown_ms: i64, // Avoid alert spam
}

fn default_cooldown_ms() -> i64 {
    300000 // 5 minutes
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlertChannel {
    Webhook {
        url: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        secret: Option<String>, // For HMAC signature
        format: WebhookFormat,
    },
    Email {
        smtp_host: String,
        smtp_port: u16,
        username: String,
        password: String,
        from: String,
        to: Vec<String>,
        use_tls: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebhookFormat {
    Slack,
    Discord,
    Generic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertThresholds {
    pub error_rate_percent: f64,   // Ex: 5.0 = 5%
    pub latency_p99_ms: i64,       // Ex: 500ms
    pub active_attempts_max: i64,  // Ex: 1000
    pub disk_usage_percent: f64,   // Ex: 90%
    pub memory_usage_percent: f64, // Ex: 85%
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            error_rate_percent: 5.0,
            latency_p99_ms: 500,
            active_attempts_max: 1000,
            disk_usage_percent: 90.0,
            memory_usage_percent: 85.0,
        }
    }
}

// ========================
// Alert Types
// ========================

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlertType {
    HighErrorRate {
        current: f64,
        threshold: f64,
    },
    HighLatency {
        p99_ms: i64,
        threshold_ms: i64,
    },
    Overload {
        active_attempts: i64,
        max: i64,
    },
    DiskSpaceLow {
        usage_percent: f64,
        threshold: f64,
    },
    MemoryHigh {
        usage_percent: f64,
        threshold: f64,
    },
    SecurityViolation {
        attempt_id: String,
        violation_type: String,
        count: i32,
    },
    ExamSealed {
        attempt_id: String,
        reason: String,
    },
    SystemStartup,
    SystemShutdown,
}

impl AlertType {
    /// Returns a stable key for cooldown tracking
    fn cooldown_key(&self) -> String {
        match self {
            AlertType::HighErrorRate { .. } => "high_error_rate".to_string(),
            AlertType::HighLatency { .. } => "high_latency".to_string(),
            AlertType::Overload { .. } => "overload".to_string(),
            AlertType::DiskSpaceLow { .. } => "disk_space_low".to_string(),
            AlertType::MemoryHigh { .. } => "memory_high".to_string(),
            AlertType::SecurityViolation { attempt_id, .. } => {
                format!("security_violation_{}", attempt_id)
            }
            AlertType::ExamSealed { attempt_id, .. } => format!("exam_sealed_{}", attempt_id),
            AlertType::SystemStartup => "system_startup".to_string(),
            AlertType::SystemShutdown => "system_shutdown".to_string(),
        }
    }

    /// Returns a human-readable title for the alert
    fn title(&self) -> String {
        match self {
            AlertType::HighErrorRate { current, threshold } => {
                format!(
                    "High Error Rate: {:.2}% (threshold: {:.2}%)",
                    current, threshold
                )
            }
            AlertType::HighLatency {
                p99_ms,
                threshold_ms,
            } => {
                format!("High Latency: {}ms (threshold: {}ms)", p99_ms, threshold_ms)
            }
            AlertType::Overload {
                active_attempts,
                max,
            } => {
                format!(
                    "System Overload: {} attempts (max: {})",
                    active_attempts, max
                )
            }
            AlertType::DiskSpaceLow {
                usage_percent,
                threshold,
            } => {
                format!(
                    "Low Disk Space: {:.1}% (threshold: {:.1}%)",
                    usage_percent, threshold
                )
            }
            AlertType::MemoryHigh {
                usage_percent,
                threshold,
            } => {
                format!(
                    "High Memory Usage: {:.1}% (threshold: {:.1}%)",
                    usage_percent, threshold
                )
            }
            AlertType::SecurityViolation {
                attempt_id,
                violation_type,
                count,
            } => {
                format!(
                    "Security Violation: {} (attempt: {}, count: {})",
                    violation_type, attempt_id, count
                )
            }
            AlertType::ExamSealed { attempt_id, reason } => {
                format!("Exam Sealed: {} ({})", attempt_id, reason)
            }
            AlertType::SystemStartup => "System Startup".to_string(),
            AlertType::SystemShutdown => "System Shutdown".to_string(),
        }
    }

    /// Returns severity level
    fn severity(&self) -> &str {
        match self {
            AlertType::SystemStartup | AlertType::SystemShutdown => "info",
            AlertType::HighErrorRate { .. }
            | AlertType::HighLatency { .. }
            | AlertType::Overload { .. }
            | AlertType::DiskSpaceLow { .. }
            | AlertType::MemoryHigh { .. } => "warning",
            AlertType::SecurityViolation { .. } | AlertType::ExamSealed { .. } => "critical",
        }
    }
}

// ========================
// Alert Structure
// ========================

#[derive(Debug, Clone, Serialize)]
pub struct Alert {
    timestamp: i64,
    alert_type: AlertType,
    title: String,
    severity: String,
}

impl Alert {
    fn new(alert_type: AlertType) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let title = alert_type.title();
        let severity = alert_type.severity().to_string();

        Self {
            timestamp,
            alert_type,
            title,
            severity,
        }
    }
}

// ========================
// Cooldown Tracker
// ========================

lazy_static::lazy_static! {
    static ref COOLDOWN_TRACKER: Mutex<HashMap<String, i64>> = Mutex::new(HashMap::new());
}

fn should_send_alert(key: &str, cooldown_ms: i64) -> bool {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;

    let mut tracker = COOLDOWN_TRACKER.lock().unwrap();

    if let Some(&last_sent) = tracker.get(key) {
        if now - last_sent < cooldown_ms {
            return false;
        }
    }

    tracker.insert(key.to_string(), now);
    true
}

// ========================
// Main Send Function
// ========================

pub async fn send_alert(alert_type: AlertType, config: &AlertConfig) -> Result<()> {
    if !config.enabled {
        return Ok(());
    }

    let key = alert_type.cooldown_key();

    // Check cooldown (except for system startup/shutdown)
    if !matches!(
        alert_type,
        AlertType::SystemStartup | AlertType::SystemShutdown
    ) {
        if !should_send_alert(&key, config.cooldown_ms) {
            info!("Alert {} suppressed due to cooldown", key);
            return Ok(());
        }
    }

    let alert = Alert::new(alert_type);
    info!(
        "Sending alert: {} (severity: {})",
        alert.title, alert.severity
    );

    // Send to all configured channels
    for channel in &config.channels {
        let result = match channel {
            AlertChannel::Webhook { .. } => send_webhook(channel, &alert).await,
            AlertChannel::Email { .. } => send_email(channel, &alert).await,
        };

        if let Err(e) = result {
            error!("Failed to send alert via channel: {}", e);
        }
    }

    Ok(())
}

// ========================
// Webhook Functions
// ========================

pub async fn send_webhook(channel: &AlertChannel, alert: &Alert) -> Result<()> {
    if let AlertChannel::Webhook {
        url,
        secret,
        format,
    } = channel
    {
        let payload = match format {
            WebhookFormat::Slack => format_slack_message(alert),
            WebhookFormat::Discord => format_discord_message(alert),
            WebhookFormat::Generic => format_generic_message(alert),
        };

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()?;

        let mut request = client.post(url).json(&payload);

        // Add HMAC signature if secret is provided
        if let Some(secret_key) = secret {
            let signature = compute_hmac_signature(secret_key, &payload)?;
            request = request.header("X-Signature-256", signature);
        }

        let response = request.send().await?;

        if !response.status().is_success() {
            anyhow::bail!("Webhook returned status: {}", response.status());
        }

        info!("Alert sent via webhook to {}", url);
        Ok(())
    } else {
        anyhow::bail!("Invalid channel type for webhook")
    }
}

fn compute_hmac_signature(secret: &str, payload: &serde_json::Value) -> Result<String> {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    type HmacSha256 = Hmac<Sha256>;

    let payload_str = serde_json::to_string(payload)?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| anyhow::anyhow!("HMAC error: {}", e))?;
    mac.update(payload_str.as_bytes());
    let result = mac.finalize();
    Ok(hex::encode(result.into_bytes()))
}

// ========================
// Format Functions
// ========================

pub fn format_slack_message(alert: &Alert) -> serde_json::Value {
    let color = match alert.severity.as_str() {
        "critical" => "danger",
        "warning" => "warning",
        _ => "good",
    };

    serde_json::json!({
        "attachments": [{
            "color": color,
            "title": alert.title,
            "text": format!("Severity: {}", alert.severity),
            "fields": [
                {
                    "title": "Timestamp",
                    "value": alert.timestamp.to_string(),
                    "short": true
                }
            ],
            "footer": "QCM Alert System",
            "ts": alert.timestamp / 1000
        }]
    })
}

pub fn format_discord_message(alert: &Alert) -> serde_json::Value {
    let color = match alert.severity.as_str() {
        "critical" => 0xFF0000, // Red
        "warning" => 0xFFA500,  // Orange
        _ => 0x00FF00,          // Green
    };

    serde_json::json!({
        "embeds": [{
            "title": alert.title,
            "description": format!("Severity: {}", alert.severity),
            "color": color,
            "timestamp": chrono::DateTime::from_timestamp(alert.timestamp / 1000, 0)
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_default(),
            "footer": {
                "text": "QCM Alert System"
            }
        }]
    })
}

pub fn format_generic_message(alert: &Alert) -> serde_json::Value {
    serde_json::json!({
        "timestamp": alert.timestamp,
        "title": alert.title,
        "severity": alert.severity,
        "alert_type": alert.alert_type
    })
}

// ========================
// Email Functions
// ========================

pub async fn send_email(channel: &AlertChannel, alert: &Alert) -> Result<()> {
    use lettre::message::header::ContentType;
    use lettre::transport::smtp::authentication::Credentials;
    use lettre::{Message, SmtpTransport, Transport};

    if let AlertChannel::Email {
        smtp_host,
        smtp_port,
        username,
        password,
        from,
        to,
        use_tls,
    } = channel
    {
        let subject = format!("[{}] {}", alert.severity.to_uppercase(), alert.title);

        let body = format!(
            "Alert Details:\n\n\
             Severity: {}\n\
             Timestamp: {}\n\
             Type: {:?}\n\n\
             This is an automated alert from the QCM system.",
            alert.severity, alert.timestamp, alert.alert_type
        );

        for recipient in to {
            let email = Message::builder()
                .from(from.parse()?)
                .to(recipient.parse()?)
                .subject(&subject)
                .header(ContentType::TEXT_PLAIN)
                .body(body.clone())?;

            let creds = Credentials::new(username.clone(), password.clone());

            let mailer = if *use_tls {
                SmtpTransport::starttls_relay(smtp_host)?
                    .credentials(creds)
                    .port(*smtp_port)
                    .build()
            } else {
                SmtpTransport::builder_dangerous(smtp_host)
                    .credentials(creds)
                    .port(*smtp_port)
                    .build()
            };

            tokio::task::spawn_blocking(move || mailer.send(&email))
                .await?
                .context("Failed to send email")?;
        }

        info!("Alert sent via email");
        Ok(())
    } else {
        anyhow::bail!("Invalid channel type for email")
    }
}

// ========================
// Metrics Watcher
// ========================

// Note: The metrics watcher is implemented in main.rs where it has access to AppState
// This stub is kept for API compatibility
