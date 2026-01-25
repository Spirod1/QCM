#!/usr/bin/env bash
set -euo pipefail

# build_check: fast CI-like local check.
# Usage:
#   ./scripts/build_check.sh
#   STRICT=1 ./scripts/build_check.sh

cd "$(dirname "$0")/.."

echo "[INFO] rustc:"
rustc -V
echo "[INFO] cargo:"
cargo -V

if [[ "${STRICT:-0}" == "1" ]]; then
  echo "[INFO] STRICT=1 => -Dwarnings"
  export RUSTFLAGS="-Dwarnings"
fi

echo "[INFO] cargo fmt --check"
cargo fmt --all -- --check

echo "[INFO] cargo check --all-targets"
cargo check --all-targets

echo "[INFO] cargo test"
cargo test

echo "[INFO] cargo build --release"
cargo build --release

echo "[OK] build_check complete."
