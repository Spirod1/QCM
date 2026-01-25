#!/usr/bin/env bash
set -euo pipefail

# CDC-grade evidence packaging:
# - copies outputs (if present) + report templates + configs + env snapshot
# - generates MANIFEST.json (file list + size + sha256)
# - produces a final archive artifacts/proofs_bundle_YYYYMMDD_HHMM.zip (or .tar.gz fallback)

ts="$(date +%Y%m%d_%H%M)"
root="artifacts/proofs/${ts}"
bundle_zip="artifacts/proofs_bundle_${ts}.zip"
bundle_tgz="artifacts/proofs_bundle_${ts}.tar.gz"

mkdir -p "${root}"

log() { printf '[collect_proofs] %s\n' "$*" >&2; }

have() { command -v "$1" >/dev/null 2>&1; }

sha256_file() {
  local f="$1"
  if have sha256sum; then
    sha256sum "$f" | awk '{print $1}'
  elif have shasum; then
    shasum -a 256 "$f" | awk '{print $1}'
  elif have openssl; then
    # openssl output format: "SHA256(file)= <hash>"
    openssl dgst -sha256 "$f" | awk '{print $NF}'
  else
    echo "NO_SHA256_TOOL"
  fi
}

# 1) Copy known artifact outputs (best-effort: only if present).
# Keep it simple: copy whole dirs to preserve context.
copy_if_dir() {
  local d="$1"
  if [ -d "$d" ]; then
    log "copy dir: $d"
    cp -a "$d" "${root}/"
  fi
}
copy_if_file() {
  local f="$1"
  if [ -f "$f" ]; then
    log "copy file: $f"
    mkdir -p "${root}/_files"
    cp -a "$f" "${root}/_files/"
  fi
}

# Common outputs produced by scripts/run_perf.sh and other ops scripts.
copy_if_dir "artifacts/perf"
copy_if_dir "artifacts/load"
copy_if_dir "artifacts/security"
copy_if_dir "artifacts/restore"
copy_if_dir "artifacts/logs"
copy_if_dir "artifacts/metrics"
copy_if_dir "artifacts/proofs_extra" # optional dropzone

# Some repos place k6 summaries elsewhere; copy if present.
copy_if_dir "tools/load/results"
copy_if_dir "k6/results"

# 2) Copy report templates into the proof folder for immediate filling.
mkdir -p "${root}/reports"
if [ -d "docs/proofs" ]; then
  if [ -f "docs/proofs/load-test-report-template.md" ]; then
    cp -a "docs/proofs/load-test-report-template.md" "${root}/reports/load-test-report.md"
  fi
  if [ -f "docs/proofs/restore-drill-report-template.md" ]; then
    cp -a "docs/proofs/restore-drill-report-template.md" "${root}/reports/restore-drill-report.md"
  fi
  if [ -f "docs/proofs/security-validation-report-template.md" ]; then
    cp -a "docs/proofs/security-validation-report-template.md" "${root}/reports/security-validation-report.md"
  fi
  # Copy any other templates with a conservative naming.
  for t in docs/proofs/*template*.md; do
    [ -f "$t" ] || continue
    bn="$(basename "$t")"
    cp -a "$t" "${root}/reports/${bn}"
  done
fi

# 3) Copy the exact configuration used.
mkdir -p "${root}/config"
if [ -d "config" ]; then
  cp -a config/*.toml "${root}/config/" 2>/dev/null || true
fi

# 4) Environment snapshot (Linux/Raspberry + macOS friendly).
env_out="${root}/env_snapshot.txt"
{
  echo "timestamp: $(date -Is 2>/dev/null || date)"
  echo "pwd: $(pwd)"
  echo "user: $(id -u 2>/dev/null || true) / $(whoami 2>/dev/null || true)"
  echo
  echo "=== uname ==="
  uname -a 2>/dev/null || true
  echo
  echo "=== kernel ==="
  (uname -r 2>/dev/null || true)
  echo
  echo "=== cpu ==="
  if have lscpu; then lscpu; fi
  if [ -f /proc/cpuinfo ]; then
    echo
    echo "--- /proc/cpuinfo ---"
    cat /proc/cpuinfo
  elif have sysctl; then
    echo
    echo "--- sysctl cpu ---"
    sysctl -a 2>/dev/null | grep -E 'machdep.cpu|hw\.cpu|hw\.memsize' || true
  fi
  echo
  echo "=== ram ==="
  if have free; then free -h; fi
  if [ -f /proc/meminfo ]; then
    echo
    echo "--- /proc/meminfo ---"
    cat /proc/meminfo
  fi
  echo
  echo "=== disk ==="
  if have df; then df -h; fi
  echo
  echo "=== ulimit ==="
  (ulimit -a 2>/dev/null || true)
  echo
  echo "=== rust/cargo (if available) ==="
  if have rustc; then rustc -V; fi
  if have cargo; then cargo -V; fi
} > "${env_out}"

# 5) Manifest generation (MANIFEST.json).
manifest="${root}/MANIFEST.json"
log "generating manifest: ${manifest}"

json_escape() {
  # basic escaping for paths (quotes + backslashes)
  printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'
}

{
  printf '{\n'
  printf '  "created_at": "%s",\n' "$(date -Is 2>/dev/null || date)"
  printf '  "root": "%s",\n' "$(json_escape "${root}")"
  printf '  "files": [\n'
  first=1
  # Find all files under root (excluding MANIFEST.json itself while generating)
  while IFS= read -r -d '' f; do
    rel="${f#${root}/}"
    [ "$rel" = "MANIFEST.json" ] && continue
    size="$(wc -c <"$f" | tr -d ' ')"
    sha="$(sha256_file "$f")"
    rel_esc="$(json_escape "$rel")"
    if [ "$first" -eq 1 ]; then
      first=0
    else
      printf ',\n'
    fi
    printf '    {"path":"%s","size":%s,"sha256":"%s"}' "$rel_esc" "$size" "$sha"
  done < <(find "${root}" -type f -print0)
  printf '\n  ]\n'
  printf '}\n'
} > "${manifest}"

# 6) Archive final.
mkdir -p "artifacts"

if have zip; then
  log "creating zip: ${bundle_zip}"
  # Keep relative paths inside the archive
  (cd artifacts && zip -r "$(basename "${bundle_zip}")" "proofs/${ts}" >/dev/null)
  log "bundle created: ${bundle_zip}"
else
  log "zip not found; creating tar.gz: ${bundle_tgz}"
  tar -czf "${bundle_tgz}" -C artifacts "proofs/${ts}"
  log "bundle created: ${bundle_tgz}"
fi

log "NOTE: bundle may include config secrets; store it as confidential."

log "DONE. Fill reports in: ${root}/reports/"
