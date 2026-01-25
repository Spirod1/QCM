# CHANGELOG — Step28 (Validation CDC : SLO + charge + sécurité + fuzz + runbooks)

## Ajouts
- `docs/slo.md`
- `docs/security-validation-plan.md`
- `docs/ops/backup-policy.md`
- `docs/ops/restore-drills.md`
- `docs/ops/exam-freeze-and-rollback.md`
- `docs/ops/incident-response.md`
- `tools/load/README.md`
- `tools/load/k6/_common.js`
- `tools/load/k6/burst_start.js`
- `tools/load/k6/steady.js`
- `tools/load/k6/soak.js`
- `tools/load/k6/seal_finish.js`
- `tools/security/checklists/web-app.md`
- `tools/security/checklists/exam-protocol.md`
- `tools/security/report_templates/security_report.md`
- `tools/fuzz/README.md`
- `tools/fuzz/fuzz/Cargo.toml`
- `tools/fuzz/fuzz/fuzz_targets/expk_extract.rs`

## Modifications
- `src/lib.rs` : export `native` pour le fuzz harness (aucun changement de logique métier).

## Notes
- Aucune suppression de `native/` ni des features `native_c` / `native_asm`.
- Aucun changement côté client exposant des bonnes réponses (invariant EXAM).
