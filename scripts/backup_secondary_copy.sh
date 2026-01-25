#!/usr/bin/env bash
set -euo pipefail

# Usage: scripts/backup_secondary_copy.sh <PRIMARY_BACKUP_PATH> <SECONDARY_DIR>
# Copies <PRIMARY_BACKUP_PATH> and its .sha256 alongside into SECONDARY_DIR atomically.

PRIMARY="${1:-}"
SECONDARY_DIR="${2:-}"

if [[ -z "$PRIMARY" || -z "$SECONDARY_DIR" ]]; then
  echo "usage: $0 <PRIMARY_BACKUP_PATH> <SECONDARY_DIR>" >&2
  exit 2
fi

SHA="${PRIMARY}.sha256"
if [[ ! -f "$PRIMARY" || ! -f "$SHA" ]]; then
  echo "missing backup or sha256: $PRIMARY / $SHA" >&2
  exit 3
fi

mkdir -p "$SECONDARY_DIR"

base="$(basename "$PRIMARY")"
tmp_db="$SECONDARY_DIR/${base}.tmp"
tmp_sha="$SECONDARY_DIR/${base}.sha256.tmp"

cp -f "$PRIMARY" "$tmp_db"
cp -f "$SHA" "$tmp_sha"

mv -f "$tmp_db" "$SECONDARY_DIR/${base}"
mv -f "$tmp_sha" "$SECONDARY_DIR/${base}.sha256"

echo "secondary backup copied:"
echo " - $SECONDARY_DIR/${base}"
echo " - $SECONDARY_DIR/${base}.sha256"
