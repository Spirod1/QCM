#!/usr/bin/env bash
set -euo pipefail

echo "== rustc"
rustc -Vv

echo "== cargo build --release"
cargo build --release

BIN_PATH="target/release/qcm_server"
if [[ ! -f "${BIN_PATH}" ]]; then
  echo "error: missing ${BIN_PATH}"
  exit 1
fi

echo "== binary size"
ls -lh "${BIN_PATH}"

# Optional musl build (requires toolchain installed):
# cargo build --release --target x86_64-unknown-linux-musl
# ls -lh target/x86_64-unknown-linux-musl/release/qcm_server
