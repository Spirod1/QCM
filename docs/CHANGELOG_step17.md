# Changelog — Step17 (CDC Spec Lock Config Sync FixReadyApply)

Date: 2026-01-22

## Fix
- Fix: `client_runtime` is now applied on every `/ready` path (start + resume/refresh), immediately after the `POST /exam/<id>/ready` response.

## Files modified
- `public/static/app.js`
