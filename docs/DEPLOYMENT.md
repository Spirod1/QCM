# QCM Platform Deployment Guide

Complete deployment guide for production installation of the QCM examination platform.

**Version**: 1.0  
**Last Updated**: 2026-01-25

---

## Table of Contents

1. [System Requirements](#system-requirements)
2. [Pre-Installation](#pre-installation)
3. [Installation](#installation)
4. [Configuration](#configuration)
5. [SSL/TLS Setup](#ssltls-setup)
6. [Nginx Reverse Proxy](#nginx-reverse-proxy)
7. [Systemd Service](#systemd-service)
8. [Database Management](#database-management)
9. [Backup & Restore](#backup--restore)
10. [Monitoring](#monitoring)
11. [Security Hardening](#security-hardening)
12. [Troubleshooting](#troubleshooting)

---

## System Requirements

### Minimum Requirements
- **OS**: Ubuntu 22.04 LTS or Debian 12 (recommended)
- **CPU**: 2 cores (4+ recommended for >100 concurrent users)
- **RAM**: 4 GB (8 GB+ recommended for production)
- **Storage**: 20 GB (SSD recommended)
- **Network**: 100 Mbps+

### Software Dependencies
- **Rust**: 1.70+ (for building from source)
- **SQLite**: 3.35+ (bundled with application)
- **Nginx**: 1.18+ (reverse proxy)
- **Certbot**: Latest (for Let's Encrypt SSL)

### Cryptography
The server uses **Rustls with AWS-LC-RS**, a memory-safe TLS implementation featuring:
- **Optimized assembly code** (AVX-512 on x86-64, NEON on ARM)
- **FIPS 140-3 compliance** available for regulated environments
- **No system dependencies required** - fully self-contained binary
- **Enhanced security** through Rust's memory safety guarantees

### Supported Platforms
- ✅ Ubuntu 22.04 LTS
- ✅ Debian 12
- ✅ RHEL/Rocky Linux 9
- ✅ Alpine Linux 3.18+

---

## Pre-Installation

### 1. Update System
```bash
sudo apt update && sudo apt upgrade -y
```

### 2. Install System Dependencies
```bash
# Ubuntu/Debian
sudo apt install -y \
  build-essential \
  pkg-config \
  curl \
  git \
  ufw \
  fail2ban \
  nginx \
  certbot \
  python3-certbot-nginx

# RHEL/Rocky
sudo dnf install -y \
  gcc \
  gcc-c++ \
  make \
  curl \
  git \
  firewalld \
  fail2ban \
  nginx \
  certbot \
  python3-certbot-nginx
```

### 3. Install Rust (if building from source)
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
rustup default stable
```

### 4. Create System User
```bash
sudo useradd -r -s /bin/false -d /opt/qcm -m qcm
```

---

## Installation

### Option A: Install from Pre-Built Binary

```bash
# Download latest release
wget https://github.com/Spirod1/QCM/releases/latest/download/qcm_server
chmod +x qcm_server
sudo mv qcm_server /usr/local/bin/

# Verify installation
/usr/local/bin/qcm_server --version
```

### Option B: Build from Source

```bash
# Clone repository
cd /opt
sudo -u qcm git clone https://github.com/Spirod1/QCM.git
cd QCM

# Build release binary
cargo build --release

# Install binary
sudo cp target/release/qcm_server /usr/local/bin/
sudo chmod +x /usr/local/bin/qcm_server
```

### Create Directory Structure

```bash
# Create directories
sudo mkdir -p /etc/qcm
sudo mkdir -p /var/lib/qcm/data
sudo mkdir -p /var/lib/qcm/db
sudo mkdir -p /var/log/qcm
sudo mkdir -p /opt/qcm/public

# Set permissions
sudo chown -R qcm:qcm /var/lib/qcm
sudo chown -R qcm:qcm /var/log/qcm
sudo chown -R qcm:qcm /opt/qcm
sudo chmod 750 /etc/qcm
sudo chmod 750 /var/lib/qcm
```

### Copy Static Files

```bash
# Copy public assets
sudo cp -r public/* /opt/qcm/public/
sudo chown -R qcm:qcm /opt/qcm/public
```

---

## Configuration

### Create Configuration File

Create `/etc/qcm/config.toml`:

```toml
[server]
listen = "127.0.0.1:8080"
public_dir = "/opt/qcm/public"
data_dir = "/var/lib/qcm/data"
freeze_file_path = "/var/lib/qcm/freeze.lock"

[db]
path = "/var/lib/qcm/db/qcm.db"
pool_size = 10
# Enable WAL mode for better concurrency
pragma = ["journal_mode=WAL", "synchronous=NORMAL", "cache_size=-64000"]

[tls]
enable = false  # TLS handled by Nginx
# cert_path = "/etc/letsencrypt/live/example.com/fullchain.pem"
# key_path = "/etc/letsencrypt/live/example.com/privkey.pem"

[security]
csrf_token_bytes = 32
session_timeout_seconds = 3600
password_min_length = 8
max_login_attempts = 5
lockout_duration_seconds = 900

[limits]
max_request_body_bytes = 10485760  # 10 MB
max_concurrent_requests = 1000
request_timeout_seconds = 30

# Alerting configuration (optional)
[alerting]
enabled = true

# Email alerts (SMTP)
[[alerting.channels]]
type = "email"
enabled = true
smtp_host = "smtp.example.com"
smtp_port = 587
smtp_username = "alerts@example.com"
smtp_password = "your_smtp_password"
smtp_from = "QCM Platform <alerts@example.com>"
smtp_to = ["admin@example.com"]

# Webhook alerts (Slack/Discord)
[[alerting.channels]]
type = "webhook"
enabled = true
url = "https://hooks.slack.com/services/YOUR/WEBHOOK/URL"
method = "POST"

# Alert thresholds
[alerting.thresholds]
error_rate_percent = 5.0
high_latency_ms = 2000
overload_requests = 950
```

### Set Configuration Permissions

```bash
sudo chown root:qcm /etc/qcm/config.toml
sudo chmod 640 /etc/qcm/config.toml
```

---

## SSL/TLS Setup

### Using Let's Encrypt (Recommended)

```bash
# Stop Nginx temporarily
sudo systemctl stop nginx

# Obtain certificate
sudo certbot certonly --standalone \
  -d qcm.example.com \
  --email admin@example.com \
  --agree-tos \
  --non-interactive

# Restart Nginx
sudo systemctl start nginx

# Test auto-renewal
sudo certbot renew --dry-run
```

### Using Self-Signed Certificate (Development Only)

```bash
# Generate certificate using built-in tool
sudo -u qcm /usr/local/bin/qcm_server gen-cert \
  --cert /etc/qcm/cert.pem \
  --key /etc/qcm/key.pem \
  --host qcm.example.com
```

---

## Nginx Reverse Proxy

### Create Nginx Configuration

Create `/etc/nginx/sites-available/qcm`:

```nginx
# Rate limiting zones
limit_req_zone $binary_remote_addr zone=qcm_api:10m rate=100r/m;
limit_req_zone $binary_remote_addr zone=qcm_login:10m rate=5r/m;
limit_req_zone $binary_remote_addr zone=qcm_exam:10m rate=30r/m;

# Upstream backend
upstream qcm_backend {
    server 127.0.0.1:8080 max_fails=3 fail_timeout=30s;
    keepalive 32;
}

# HTTP to HTTPS redirect
server {
    listen 80;
    listen [::]:80;
    server_name qcm.example.com;
    
    location /.well-known/acme-challenge/ {
        root /var/www/html;
    }
    
    location / {
        return 301 https://$host$request_uri;
    }
}

# HTTPS server
server {
    listen 443 ssl http2;
    listen [::]:443 ssl http2;
    server_name qcm.example.com;

    # SSL configuration
    ssl_certificate /etc/letsencrypt/live/qcm.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/qcm.example.com/privkey.pem;
    ssl_session_timeout 1d;
    ssl_session_cache shared:SSL:50m;
    ssl_session_tickets off;

    # Modern SSL configuration
    ssl_protocols TLSv1.3 TLSv1.2;
    ssl_ciphers 'ECDHE-ECDSA-AES128-GCM-SHA256:ECDHE-RSA-AES128-GCM-SHA256:ECDHE-ECDSA-AES256-GCM-SHA384:ECDHE-RSA-AES256-GCM-SHA384';
    ssl_prefer_server_ciphers off;

    # HSTS
    add_header Strict-Transport-Security "max-age=63072000; includeSubDomains; preload" always;

    # Security headers
    add_header X-Frame-Options "DENY" always;
    add_header X-Content-Type-Options "nosniff" always;
    add_header X-XSS-Protection "1; mode=block" always;
    add_header Referrer-Policy "strict-origin-when-cross-origin" always;

    # CSP header
    add_header Content-Security-Policy "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: https:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'" always;

    # Logging
    access_log /var/log/nginx/qcm_access.log;
    error_log /var/log/nginx/qcm_error.log;

    # Max body size
    client_max_body_size 10M;

    # Login endpoints (strict rate limiting)
    location ~ ^/(login|admin/login|grader/login) {
        limit_req zone=qcm_login burst=2 nodelay;
        proxy_pass http://qcm_backend;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }

    # Exam endpoints (moderate rate limiting)
    location ~ ^/exam/ {
        limit_req zone=qcm_exam burst=10 nodelay;
        proxy_pass http://qcm_backend;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }

    # API endpoints (general rate limiting)
    location ~ ^/(admin|api|training)/ {
        limit_req zone=qcm_api burst=20 nodelay;
        proxy_pass http://qcm_backend;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }

    # Static files
    location ~ ^/(static|js|css|images)/ {
        proxy_pass http://qcm_backend;
        proxy_cache_valid 200 1h;
        expires 1h;
        add_header Cache-Control "public, immutable";
    }

    # Health checks (no rate limiting)
    location ~ ^/(healthz|readyz) {
        proxy_pass http://qcm_backend;
        access_log off;
    }

    # Metrics endpoint (restrict to localhost)
    location /metrics {
        allow 127.0.0.1;
        deny all;
        proxy_pass http://qcm_backend;
    }

    # All other requests
    location / {
        proxy_pass http://qcm_backend;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Connection "";
    }
}
```

### Enable Nginx Configuration

```bash
# Test configuration
sudo nginx -t

# Enable site
sudo ln -s /etc/nginx/sites-available/qcm /etc/nginx/sites-enabled/

# Reload Nginx
sudo systemctl reload nginx
```

---

## Systemd Service

### Create Service File

Create `/etc/systemd/system/qcm.service`:

```ini
[Unit]
Description=QCM Examination Platform
After=network.target
Wants=network-online.target

[Service]
Type=simple
User=qcm
Group=qcm
WorkingDirectory=/opt/qcm

# Start command
ExecStart=/usr/local/bin/qcm_server --config /etc/qcm/config.toml serve

# Restart policy
Restart=always
RestartSec=10
StartLimitInterval=60
StartLimitBurst=3

# Logging
StandardOutput=journal
StandardError=journal
SyslogIdentifier=qcm

# Environment
Environment="RUST_LOG=info"
Environment="RUST_BACKTRACE=1"

# Security hardening
NoNewPrivileges=true
PrivateTmp=true
PrivateDevices=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/qcm /var/log/qcm
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6
RestrictNamespaces=true
LockPersonality=true
MemoryDenyWriteExecute=true
RestrictRealtime=true
RestrictSUIDSGID=true
RemoveIPC=true
PrivateMounts=true

# Resource limits
LimitNOFILE=65536
LimitNPROC=4096
TasksMax=4096

# Capabilities
CapabilityBoundingSet=
AmbientCapabilities=

[Install]
WantedBy=multi-user.target
```

### Enable and Start Service

```bash
# Reload systemd
sudo systemctl daemon-reload

# Enable service
sudo systemctl enable qcm

# Start service
sudo systemctl start qcm

# Check status
sudo systemctl status qcm

# View logs
sudo journalctl -u qcm -f
```

---

## Database Management

### Initialize Database

```bash
# Run initialization
sudo -u qcm /usr/local/bin/qcm_server --config /etc/qcm/config.toml init \
  --admin-user admin \
  --admin-pass "secure_admin_password" \
  --grader-user grader \
  --grader-pass "secure_grader_password" \
  --student-user student \
  --student-pass "secure_student_password" \
  --with-examples true
```

### Database Migrations

Migrations are automatically applied on service start. To manually verify:

```bash
sudo -u qcm sqlite3 /var/lib/qcm/db/qcm.db ".schema"
```

### Database Optimization

```bash
# Optimize database
sudo -u qcm sqlite3 /var/lib/qcm/db/qcm.db "VACUUM; ANALYZE;"

# Check database integrity
sudo -u qcm sqlite3 /var/lib/qcm/db/qcm.db "PRAGMA integrity_check;"
```

---

## Backup & Restore

### Automated Backup Script

Create `/opt/qcm/scripts/backup.sh`:

```bash
#!/bin/bash
set -e

BACKUP_DIR="/var/backups/qcm"
TIMESTAMP=$(date +%Y%m%d_%H%M%S)
BACKUP_FILE="$BACKUP_DIR/qcm_backup_$TIMESTAMP.db"

# Create backup directory
mkdir -p "$BACKUP_DIR"

# Create backup using SQLite online backup
sudo -u qcm /usr/local/bin/qcm_server --config /etc/qcm/config.toml admin backup \
  --out "$BACKUP_FILE"

# Compress backup
gzip "$BACKUP_FILE"

# Remove backups older than 30 days
find "$BACKUP_DIR" -name "qcm_backup_*.db.gz" -mtime +30 -delete

echo "Backup completed: ${BACKUP_FILE}.gz"
```

### Setup Backup Cron Job

```bash
# Make script executable
sudo chmod +x /opt/qcm/scripts/backup.sh

# Add to crontab (daily at 2 AM)
sudo crontab -e
# Add line:
0 2 * * * /opt/qcm/scripts/backup.sh >> /var/log/qcm/backup.log 2>&1
```

### Restore from Backup

```bash
# Stop service
sudo systemctl stop qcm

# Restore database
gunzip -c /var/backups/qcm/qcm_backup_TIMESTAMP.db.gz > /var/lib/qcm/db/qcm.db

# Set permissions
sudo chown qcm:qcm /var/lib/qcm/db/qcm.db

# Start service
sudo systemctl start qcm
```

---

## Monitoring

### Prometheus Integration

The application exposes metrics at `/metrics` endpoint.

Example Prometheus configuration:

```yaml
scrape_configs:
  - job_name: 'qcm'
    static_configs:
      - targets: ['localhost:8080']
    metrics_path: '/metrics'
    scrape_interval: 15s
```

### Key Metrics to Monitor

- `qcm_http_requests_total` - Total HTTP requests
- `qcm_http_request_duration_seconds` - Request latency
- `qcm_active_exams` - Active exam sessions
- `qcm_database_connections` - DB connection pool usage
- `qcm_violations_total` - Exam violations detected

### Log Monitoring

```bash
# Real-time logs
sudo journalctl -u qcm -f

# Error logs only
sudo journalctl -u qcm -p err -f

# Logs from last hour
sudo journalctl -u qcm --since "1 hour ago"
```

### Alerting

Configure alerts in `/etc/qcm/config.toml` as shown in the Configuration section.

---

## Security Hardening

### Firewall Configuration

```bash
# Enable UFW
sudo ufw enable

# Allow SSH
sudo ufw allow 22/tcp

# Allow HTTP/HTTPS
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp

# Check status
sudo ufw status
```

### Fail2ban Configuration

Create `/etc/fail2ban/filter.d/qcm.conf`:

```ini
[Definition]
failregex = ^.*"code":"invalid_credentials".*"ip":"<HOST>".*$
ignoreregex =
```

Create `/etc/fail2ban/jail.d/qcm.conf`:

```ini
[qcm]
enabled = true
port = http,https
filter = qcm
logpath = /var/log/qcm/*.log
maxretry = 5
bantime = 3600
findtime = 600
```

Restart Fail2ban:

```bash
sudo systemctl restart fail2ban
```

### Regular Security Updates

```bash
# Setup unattended upgrades
sudo apt install -y unattended-upgrades
sudo dpkg-reconfigure -plow unattended-upgrades
```

---

## Troubleshooting

### Service Won't Start

```bash
# Check service status
sudo systemctl status qcm

# Check logs
sudo journalctl -u qcm -n 50

# Verify configuration
/usr/local/bin/qcm_server --config /etc/qcm/config.toml serve --help

# Check permissions
ls -l /var/lib/qcm/db
```

### Database Locked Errors

```bash
# Check for other processes
sudo lsof /var/lib/qcm/db/qcm.db

# Ensure WAL mode is enabled
sudo -u qcm sqlite3 /var/lib/qcm/db/qcm.db "PRAGMA journal_mode;"
```

### High Memory Usage

```bash
# Check current memory usage
sudo systemctl status qcm

# Adjust connection pool in config.toml
[db]
pool_size = 5  # Reduce from 10
```

### SSL Certificate Issues

```bash
# Test certificate
sudo certbot certificates

# Renew certificate
sudo certbot renew

# Check Nginx configuration
sudo nginx -t
```

### Performance Issues

```bash
# Check database size
du -h /var/lib/qcm/db/qcm.db

# Optimize database
sudo -u qcm sqlite3 /var/lib/qcm/db/qcm.db "VACUUM; ANALYZE;"

# Check system resources
htop
iostat -x 1
```

---

## Maintenance Tasks

### Weekly Tasks
- Review logs for errors
- Check disk space
- Verify backups are completing

### Monthly Tasks
- Update system packages
- Review security alerts
- Optimize database
- Test backup restoration

### Quarterly Tasks
- Review user accounts
- Update SSL certificates (automatic with certbot)
- Security audit
- Performance review

---

## Support

For issues or questions:
- **Documentation**: https://github.com/Spirod1/QCM/docs
- **Issues**: https://github.com/Spirod1/QCM/issues
- **Security**: security@example.com (private disclosure)

---

## License

This deployment guide is part of the QCM Platform project.

**Last Updated**: 2026-01-25  
**Version**: 1.0
