#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="${ROOT_DIR}/dist"
OUT_ZIP="${DIST_DIR}/qcm_server_release.zip"

mkdir -p "${DIST_DIR}"
rm -f "${OUT_ZIP}" "${OUT_ZIP}.sha256"

echo "== build release"
cd "${ROOT_DIR}"
cargo build --release

BIN=""
if [ -f "${ROOT_DIR}/target/release/qcm_server" ]; then
  BIN="${ROOT_DIR}/target/release/qcm_server"
elif [ -f "${ROOT_DIR}/target/release/qcm_server.exe" ]; then
  BIN="${ROOT_DIR}/target/release/qcm_server.exe"
else
  echo "ERROR: release binary not found in target/release" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

STAGE="${TMP_DIR}/release_root"
mkdir -p "${STAGE}"

echo "== stage files"
mkdir -p "${STAGE}/bin"
cp -f "${BIN}" "${STAGE}/bin/"

mkdir -p "${STAGE}/config"
if [ -f "${ROOT_DIR}/config/config.toml" ]; then
  cp -f "${ROOT_DIR}/config/config.toml" "${STAGE}/config/config.toml"
else
  echo "# config template" > "${STAGE}/config/config.toml"
fi

mkdir -p "${STAGE}/db"
cp -R "${ROOT_DIR}/db/migrations" "${STAGE}/db/"

mkdir -p "${STAGE}/public"
cp -R "${ROOT_DIR}/public/"* "${STAGE}/public/"

if [ -d "${ROOT_DIR}/deploy" ]; then
  cp -R "${ROOT_DIR}/deploy" "${STAGE}/deploy"
fi
if [ -d "${ROOT_DIR}/docs" ]; then
  cp -R "${ROOT_DIR}/docs" "${STAGE}/docs"
fi

for f in LICENSE README_FR.md; do
  if [ -f "${ROOT_DIR}/${f}" ]; then
    cp -f "${ROOT_DIR}/${f}" "${STAGE}/${f}"
  fi
done

echo "== zip release"
STAGE="${STAGE}" OUT_ZIP="${OUT_ZIP}" python3 - <<'PY'
import os, zipfile, sys
root = os.environ["STAGE"]
out_zip = os.environ["OUT_ZIP"]
with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED) as z:
    for dirpath, dirnames, filenames in os.walk(root):
        for fn in filenames:
            p = os.path.join(dirpath, fn)
            arc = os.path.relpath(p, root)
            z.write(p, arc)
print("Wrote:", out_zip)
PY
STAGE="${STAGE}" OUT_ZIP="${OUT_ZIP}" python3 - <<'PY'
import hashlib, os, sys
path = os.environ["OUT_ZIP"]
h = hashlib.sha256()
with open(path, "rb") as f:
    for chunk in iter(lambda: f.read(1024*1024), b""):
        h.update(chunk)
digest = h.hexdigest()
with open(path + ".sha256", "w", encoding="utf-8") as out:
    out.write(f"{digest}  {os.path.basename(path)}\n")
print("SHA256:", digest)
PY

echo "== done"
ls -lh "${OUT_ZIP}" "${OUT_ZIP}.sha256"
