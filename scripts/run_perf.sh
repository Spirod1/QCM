#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:3000}"
mkdir -p artifacts/perf

echo "== k6 load"
k6 run --summary-export artifacts/perf/k6_summary.json k6/load_exam_1000.js | tee artifacts/perf/k6_summary.txt

echo "== metrics sample"
curl -fsS "${BASE_URL}/metrics" | head -n 120 > artifacts/perf/metrics_sample.txt

echo "== done"
ls -lh artifacts/perf
