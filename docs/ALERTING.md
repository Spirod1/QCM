# Alerting System Documentation

## Overview

The QCM alerting system provides real-time notifications for production monitoring events, security incidents, and system health issues. It supports multiple notification channels including webhooks (Slack, Discord, Generic) and email.

## Features

- **Multiple Alert Types**: System events, performance thresholds, security violations, exam sealing
- **Multiple Channels**: Webhooks (Slack, Discord, Generic format) and SMTP email
- **Cooldown Protection**: Prevents alert spam with configurable cooldown periods
- **HMAC Signatures**: Optional webhook signature for secure integrations
- **Background Monitoring**: Automatic metrics watcher for threshold-based alerts

## Configuration

### Basic Configuration

Add the following section to your `config/config.toml`:

```toml
[alerting]
enabled = true
cooldown_ms = 300000  # 5 minutes between similar alerts

[alerting.thresholds]
error_rate_percent = 5.0
latency_p99_ms = 500
active_attempts_max = 1000
disk_usage_percent = 90.0
memory_usage_percent = 85.0
```

### Webhook Channels

#### Slack

```toml
[[alerting.channels]]
type = "webhook"
url = "https://hooks.slack.com/services/YOUR/WEBHOOK/URL"
format = "slack"
secret = "optional-hmac-secret"  # Optional: for signature verification
```

To get a Slack webhook URL:
1. Go to https://api.slack.com/messaging/webhooks
2. Create a new webhook for your workspace
3. Copy the webhook URL

#### Discord

```toml
[[alerting.channels]]
type = "webhook"
url = "https://discord.com/api/webhooks/YOUR/WEBHOOK/URL"
format = "discord"
```

To get a Discord webhook URL:
1. In Discord, go to Server Settings → Integrations → Webhooks
2. Click "New Webhook"
3. Configure the channel and copy the webhook URL

#### Generic Webhook

For custom integrations:

```toml
[[alerting.channels]]
type = "webhook"
url = "https://your-service.com/alerts"
format = "generic"
secret = "your-hmac-secret"
```

The generic format sends a JSON payload:
```json
{
  "timestamp": 1234567890,
  "title": "High Error Rate: 6.50% (threshold: 5.00%)",
  "severity": "warning",
  "alert_type": {
    "type": "high_error_rate",
    "current": 6.5,
    "threshold": 5.0
  }
}
```

If a secret is provided, an `X-Signature-256` header is added with HMAC-SHA256 signature.

### Email Channel

```toml
[[alerting.channels]]
type = "email"
smtp_host = "smtp.gmail.com"
smtp_port = 587
username = "alerts@example.com"
password = "app-password"
from = "QCM Alerts <alerts@example.com>"
to = ["admin@example.com", "devops@example.com"]
use_tls = true
```

#### Gmail Configuration

For Gmail, you need to use an App Password:
1. Enable 2-Factor Authentication on your Google account
2. Go to Google Account → Security → App Passwords
3. Generate a new app password for "Mail"
4. Use this password in the configuration

## Alert Types

### System Events

- **SystemStartup**: Sent when the QCM server starts
- **SystemShutdown**: Sent during graceful shutdown

### Performance Alerts

- **HighErrorRate**: Triggered when error rate exceeds threshold
- **HighLatency**: Triggered when P99 latency exceeds threshold
- **Overload**: Triggered when active attempts exceed maximum

### Resource Alerts

- **DiskSpaceLow**: Triggered when disk usage exceeds threshold
- **MemoryHigh**: Triggered when memory usage exceeds threshold

### Security Alerts

- **SecurityViolation**: Triggered on security policy violations during exams
- **ExamSealed**: Triggered when an exam is automatically sealed due to violations

## Severity Levels

- **info**: SystemStartup, SystemShutdown
- **warning**: Performance and resource alerts
- **critical**: Security violations and exam sealing

## Cooldown Mechanism

To prevent alert spam, the system implements a cooldown period (default: 5 minutes). Once an alert is sent, subsequent alerts of the same type are suppressed for the cooldown duration.

Exception: SystemStartup and SystemShutdown alerts always send regardless of cooldown.

## Background Metrics Watcher

The metrics watcher runs every 30 seconds and checks:
- Number of active exam attempts
- Disk space usage
- (Future) Error rates from metrics
- (Future) Latency metrics
- (Future) Memory usage

## Testing Your Configuration

### Test with curl (Generic Webhook)

```bash
curl -X POST https://your-service.com/alerts \
  -H "Content-Type: application/json" \
  -d '{
    "timestamp": 1234567890,
    "title": "Test Alert",
    "severity": "info",
    "alert_type": {"type": "system_startup"}
  }'
```

### Test Slack Webhook

```bash
curl -X POST https://hooks.slack.com/services/YOUR/WEBHOOK/URL \
  -H "Content-Type: application/json" \
  -d '{
    "attachments": [{
      "color": "good",
      "title": "Test Alert",
      "text": "This is a test alert"
    }]
  }'
```

### Test Email

You can test email configuration by starting the server. It will send a SystemStartup alert to all configured email channels.

## Security Considerations

1. **Secrets Management**: Store webhook secrets and email passwords securely
2. **HTTPS**: Always use HTTPS URLs for webhooks
3. **HMAC Signatures**: Enable webhook signatures for sensitive environments
4. **Rate Limiting**: The cooldown mechanism prevents abuse
5. **Access Control**: Ensure alert channels are only accessible to authorized personnel

## Troubleshooting

### Alerts Not Sending

1. Check that `alerting.enabled = true` in config
2. Verify webhook URLs are correct and accessible
3. Check server logs for error messages
4. Verify SMTP credentials for email alerts

### Too Many Alerts

1. Increase `cooldown_ms` value
2. Adjust thresholds to reduce false positives
3. Review alert configuration and disable unnecessary channels

### Webhook Signature Verification

If your webhook endpoint verifies HMAC signatures, ensure:
1. The `secret` field is correctly configured
2. Your endpoint uses HMAC-SHA256 with the same secret
3. The payload is the JSON body as a string

Example signature verification (Python):
```python
import hmac
import hashlib

def verify_signature(secret, body, signature):
    expected = hmac.new(
        secret.encode(),
        body.encode(),
        hashlib.sha256
    ).hexdigest()
    return hmac.compare_digest(expected, signature)
```

## Examples

### Minimal Configuration (Startup Alerts Only)

```toml
[alerting]
enabled = true
cooldown_ms = 300000

[[alerting.channels]]
type = "webhook"
url = "https://hooks.slack.com/services/YOUR/WEBHOOK/URL"
format = "slack"

[alerting.thresholds]
error_rate_percent = 5.0
latency_p99_ms = 500
active_attempts_max = 1000
disk_usage_percent = 90.0
memory_usage_percent = 85.0
```

### Production Configuration (Multiple Channels)

```toml
[alerting]
enabled = true
cooldown_ms = 300000

# Slack for general alerts
[[alerting.channels]]
type = "webhook"
url = "https://hooks.slack.com/services/YOUR/WEBHOOK/URL"
format = "slack"

# Discord for security alerts
[[alerting.channels]]
type = "webhook"
url = "https://discord.com/api/webhooks/YOUR/WEBHOOK/URL"
format = "discord"

# Email for critical issues
[[alerting.channels]]
type = "email"
smtp_host = "smtp.gmail.com"
smtp_port = 587
username = "alerts@example.com"
password = "your-app-password"
from = "QCM Alerts <alerts@example.com>"
to = ["devops@example.com", "admin@example.com"]
use_tls = true

[alerting.thresholds]
error_rate_percent = 5.0
latency_p99_ms = 500
active_attempts_max = 1000
disk_usage_percent = 90.0
memory_usage_percent = 85.0
```

## Future Enhancements

Planned features for future versions:
- Integration with Prometheus AlertManager
- PagerDuty integration
- SMS alerts via Twilio
- Alert aggregation and deduplication
- Custom alert templates
- Alert routing based on severity
- Historical alert dashboard
