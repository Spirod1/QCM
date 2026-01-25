#!/usr/bin/env bash
set -euo pipefail

# Restore drill:
# - creates a primary backup
# - verifies sha256
# - boots a server on a restored DB (different port)
# - calls /readyz + admin verify-db
#
# Usage:
#   scripts/restore_drill.sh <CONFIG_PATH> [PORT]
#
# Requirements: curl

CFG="${1:-config/config.toml}"
PORT="${2:-31999}"

BIN="${BIN:-./target/release/qcm_server}"
BASE_URL="http://127.0.0.1:${PORT}"

if [[ ! -x "$BIN" ]]; then
  echo "missing server binary: $BIN (build it: cargo build --release)" >&2
  exit 2
fi

tmpdir="$(mktemp -d)"
cleanup() {
  if [[ -n "${srv_pid:-}" ]]; then
    kill "$srv_pid" >/dev/null 2>&1 || true
    wait "$srv_pid" >/dev/null 2>&1 || true
  fi
  rm -rf "$tmpdir"
}
trap cleanup EXIT

backup_path="$tmpdir/primary.sqlite"
echo "[drill] creating backup: $backup_path"
"$BIN" --config "$CFG" admin backup --out "$backup_path" --force

echo "[drill] verifying sha256"
want="$(awk '{print $1}' "${backup_path}.sha256")"
if command -v sha256sum >/dev/null 2>&1; then
  got="$(sha256sum "$backup_path" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  got="$(shasum -a 256 "$backup_path" | awk '{print $1}')"
else
  got="$(openssl dgst -sha256 "$backup_path" | awk '{print $2}')"
fi

if [[ "$got" != "$want" ]]; then
  echo "[drill] FAIL checksum mismatch (got=$got want=$want)" >&2
  exit 10
fi

restored_db="$tmpdir/restored.sqlite"
cp -f "$backup_path" "$restored_db"
cp -f "${backup_path}.sha256" "$tmpdir/restored.sqlite.sha256"

# Create a temp config by copying the original config and overriding listen/base_url/db.path
tmp_cfg="$tmpdir/config.toml"
cp -f "$CFG" "$tmp_cfg"

# Override [server].listen and [server].base_url and [db].path (best-effort TOML edit).
# This keeps all other keys identical to the provided config.
if command -v python3 >/dev/null 2>&1; then
python3 - <<'PY'
import re, sys, pathlib
cfg_path = pathlib.Path(sys.argv[1])
db_path = sys.argv[2]
base_url = sys.argv[3]
port = sys.argv[4]

s = cfg_path.read_text(encoding="utf-8")
# server.listen
s = re.sub(r'(?m)^listen\s*=\s*".*"$', f'listen = "127.0.0.1:{port}"', s, count=1)
# server.base_url (origin)
s = re.sub(r'(?m)^base_url\s*=\s*".*"$', f'base_url = "{base_url}"', s, count=1)
# db.path
s = re.sub(r'(?m)^path\s*=\s*".*"$', f'path = "{db_path}"', s, count=1)
cfg_path.write_text(s, encoding="utf-8")
PY
"$tmp_cfg" "$restored_db" "$BASE_URL" "$PORT"
else
  # Fallback: naive sed replace (expects keys to exist once).
  sed -i.bak \
    -e "s|^listen *= *\".*\"$|listen = \"127.0.0.1:${PORT}\"|g" \
    -e "s|^base_url *= *\".*\"$|base_url = \"${BASE_URL}\"|g" \
    -e "s|^path *= *\".*\"$|path = \"${restored_db}\"|g" \
    "$tmp_cfg" || true
  rm -f "$tmp_cfg.bak" || true
fi

echo "[drill] starting restored server on ${BASE_URL}"
"$BIN" --config "$tmp_cfg" serve --override-freeze >/dev/null 2>&1 &
srv_pid="$!"

deadline=$(( $(date +%s%3N) + 5000 ))
while true; do
  if curl -fsS "${BASE_URL}/readyz" >/dev/null 2>&1; then
    break
  fi
  now=$(( $(date +%s%3N) ))
  if [[ "$now" -gt "$deadline" ]]; then
    echo "[drill] FAIL server not ready" >&2
    exit 11
  fi
  sleep 0.05
done

echo "[drill] running verify-db"
"$BIN" --config "$tmp_cfg" admin verify-db --sha256 "$tmpdir/restored.sqlite.sha256"

echo "[drill] OK"
