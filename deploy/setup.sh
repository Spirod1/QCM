#!/bin/bash
# QCM Platform Setup Script (CDC §31, §33)
# Automated installation for mini-PC deployment

set -e  # Exit on error
set -u  # Exit on undefined variable

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Configuration
QCM_USER="qcm"
QCM_GROUP="qcm"
QCM_HOME="/opt/qcm"
QCM_BIN="${QCM_HOME}/bin"
QCM_CONFIG="${QCM_HOME}/config"
QCM_DATA="${QCM_HOME}/data"
SYSTEMD_SERVICE="/etc/systemd/system/qcm.service"
NGINX_CONF="/etc/nginx/sites-available/qcm"
NGINX_ENABLED="/etc/nginx/sites-enabled/qcm"

# Function to print colored messages
log_info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Check if script is run as root
if [ "$EUID" -ne 0 ]; then
    log_error "This script must be run as root"
    exit 1
fi

log_info "Starting QCM Platform installation..."

# Update system packages
log_info "Updating system packages..."
apt-get update
apt-get upgrade -y

# Install required packages
log_info "Installing required packages..."
apt-get install -y \
    build-essential \
    sqlite3 \
    nginx \
    certbot \
    python3-certbot-nginx \
    ufw \
    fail2ban

# Create QCM user and group
if ! id -u "$QCM_USER" > /dev/null 2>&1; then
    log_info "Creating QCM user and group..."
    groupadd --system "$QCM_GROUP"
    useradd --system --gid "$QCM_GROUP" --home-dir "$QCM_HOME" --shell /usr/sbin/nologin "$QCM_USER"
else
    log_info "QCM user already exists"
fi

# Create directory structure
log_info "Creating directory structure..."
mkdir -p "$QCM_BIN"
mkdir -p "$QCM_CONFIG"
mkdir -p "$QCM_DATA"
mkdir -p "${QCM_HOME}/public"
mkdir -p "${QCM_HOME}/db/migrations"
mkdir -p "${QCM_HOME}/logs"

# Copy application files
log_info "Copying application files..."
if [ -f "./qcm_server" ]; then
    cp ./qcm_server "$QCM_BIN/"
    chmod +x "${QCM_BIN}/qcm_server"
else
    log_warn "qcm_server binary not found, please build and copy manually"
fi

# Copy configuration
if [ -f "./config/config.toml" ]; then
    cp ./config/config.toml "$QCM_CONFIG/"
else
    log_warn "config.toml not found, please create manually"
fi

# Copy public files
if [ -d "./public" ]; then
    cp -r ./public/* "${QCM_HOME}/public/"
else
    log_warn "public directory not found"
fi

# Copy database migrations
if [ -d "./db/migrations" ]; then
    cp ./db/migrations/*.sql "${QCM_HOME}/db/migrations/"
else
    log_warn "Database migrations not found"
fi

# Set ownership and permissions
log_info "Setting ownership and permissions..."
chown -R "$QCM_USER:$QCM_GROUP" "$QCM_HOME"
chmod 750 "$QCM_HOME"
chmod 750 "$QCM_BIN"
chmod 750 "$QCM_CONFIG"
chmod 770 "$QCM_DATA"
chmod 755 "${QCM_HOME}/public"

# Install systemd service
log_info "Installing systemd service..."
cp ./deploy/qcm.service "$SYSTEMD_SERVICE"
systemctl daemon-reload
systemctl enable qcm.service

# Configure Nginx
log_info "Configuring Nginx..."
if [ -f "./deploy/nginx-qcm.conf" ]; then
    cp ./deploy/nginx-qcm.conf "$NGINX_CONF"
    
    # Prompt for domain name
    read -p "Enter your domain name (e.g., qcm.example.com): " DOMAIN
    if [ -n "$DOMAIN" ]; then
        sed -i "s/qcm.example.com/$DOMAIN/g" "$NGINX_CONF"
    fi
    
    # Create symlink to enable site
    ln -sf "$NGINX_CONF" "$NGINX_ENABLED"
    
    # Test Nginx configuration
    if nginx -t; then
        log_info "Nginx configuration is valid"
    else
        log_error "Nginx configuration test failed"
        exit 1
    fi
else
    log_warn "Nginx configuration not found"
fi

# Configure firewall
log_info "Configuring firewall..."
ufw --force enable
ufw default deny incoming
ufw default allow outgoing
ufw allow ssh
ufw allow 'Nginx Full'
ufw status

# Configure fail2ban
log_info "Configuring fail2ban..."
cat > /etc/fail2ban/jail.d/qcm.conf <<EOF
[qcm-auth]
enabled = true
port = http,https
filter = qcm-auth
logpath = /var/log/nginx/qcm_access.log
maxretry = 5
bantime = 3600
findtime = 600

[nginx-limit-req]
enabled = true
port = http,https
filter = nginx-limit-req
logpath = /var/log/nginx/qcm_error.log
maxretry = 10
bantime = 7200
findtime = 600
EOF

# Create fail2ban filter
cat > /etc/fail2ban/filter.d/qcm-auth.conf <<EOF
[Definition]
failregex = ^<HOST> .* "(POST|GET) /(login|admin/login|grader/login) HTTP/.*" 401
            ^<HOST> .* "(POST|GET) /(login|admin/login|grader/login) HTTP/.*" 403
ignoreregex =
EOF

systemctl enable fail2ban
systemctl restart fail2ban

# Initialize database
log_info "Initializing database..."
if [ -x "${QCM_BIN}/qcm_server" ]; then
    sudo -u "$QCM_USER" "${QCM_BIN}/qcm_server" init --config "${QCM_CONFIG}/config.toml" || log_warn "Database initialization may have failed, check logs"
else
    log_warn "Cannot initialize database, qcm_server not found or not executable"
fi

# Set up TLS certificates with Let's Encrypt
log_info "Setting up TLS certificates..."
read -p "Do you want to obtain Let's Encrypt certificates? (y/n): " SETUP_CERT
if [ "$SETUP_CERT" = "y" ] || [ "$SETUP_CERT" = "Y" ]; then
    read -p "Enter your email address for Let's Encrypt: " EMAIL
    if [ -n "$EMAIL" ] && [ -n "$DOMAIN" ]; then
        certbot --nginx -d "$DOMAIN" --non-interactive --agree-tos --email "$EMAIL"
    else
        log_warn "Email or domain not provided, skipping certificate setup"
    fi
else
    log_warn "Skipping Let's Encrypt setup. You'll need to configure TLS manually."
fi

# Start services
log_info "Starting services..."
systemctl start qcm.service
systemctl restart nginx

# Check service status
log_info "Checking service status..."
if systemctl is-active --quiet qcm.service; then
    log_info "QCM service is running"
else
    log_error "QCM service failed to start"
    systemctl status qcm.service
    exit 1
fi

if systemctl is-active --quiet nginx; then
    log_info "Nginx is running"
else
    log_error "Nginx failed to start"
    systemctl status nginx
    exit 1
fi

# Print summary
log_info "Installation complete!"
echo ""
echo "========================================="
echo "QCM Platform Installation Summary"
echo "========================================="
echo "Installation directory: $QCM_HOME"
echo "Configuration: $QCM_CONFIG/config.toml"
echo "Data directory: $QCM_DATA"
echo "Service: systemctl status qcm.service"
echo "Nginx config: $NGINX_CONF"
echo "========================================="
echo ""
log_info "Next steps:"
echo "1. Review and update configuration in ${QCM_CONFIG}/config.toml"
echo "2. Create admin user: sudo -u $QCM_USER ${QCM_BIN}/qcm_server create-admin"
echo "3. Access the application at https://${DOMAIN:-localhost}"
echo "4. Check logs: journalctl -u qcm.service -f"
echo ""
log_info "Security recommendations:"
echo "- Change default passwords immediately"
echo "- Enable and configure MFA for admin accounts"
echo "- Review firewall rules: ufw status"
echo "- Monitor logs regularly"
echo "- Keep the system updated: apt update && apt upgrade"
