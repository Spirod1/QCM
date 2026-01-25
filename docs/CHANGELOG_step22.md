# CHANGELOG — Step22 (MFA obligatoire + session hardening)

## Résumé

- Enforce MFA obligatoire pour les rôles admin/grader (bloquant) :
  - invalidation best-effort des sessions legacy sans MFA
  - erreur stable `mfa_enroll_required` (423) sur backoffice.
- Durcissement sessions :
  - idle timeout (configurable) appliqué aux rôles MFA requis
  - cookies ajoutent `Max-Age` cohérent (session + pre-MFA).
- Ops :
  - nouvelle commande CLI : `qcm_server admin mfa reset --user_id X [--force]`
  - audit obligatoire (`mfa_reset`).

**EXAM / TRAINING / Admin / Grader** : aucun changement de logique métier EXAM (anti-fuite intacte).

## Fichiers modifiés

- `config/config.toml`
- `src/config.rs`
- `src/auth.rs`
- `src/mfa.rs`
- `src/main.rs`
- `docs/mfa.md` (nouveau)
- `docs/session-security.md` (nouveau)
- `docs/CHANGELOG_step22.md` (ce fichier)
