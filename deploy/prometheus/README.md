# Prometheus alerting (QCM)

## Usage

1) Add `alerts.yml` to your Prometheus config:

- via `rule_files:` (Prometheus)
- or via Prometheus Operator `PrometheusRule` (copy rules section).

2) Ensure the target scrapes:

- `GET /metrics` (Prometheus exposition format 0.0.4)

## Notes

- Labels are intentionally low-cardinality (no attempt_id/user_id/request_id).
- Alert thresholds assume the SLO from `docs/perf_slo.md`.
