# MFA (admin / grader) — exigences opérationnelles (CDC Step22)

## Objectif

- **Admin** et **Grader** doivent obligatoirement utiliser MFA (TOTP + codes de secours).
- Sans MFA (users.mfa_enabled=0), l'accès au backoffice est **bloqué** et les sessions « legacy » sont invalidées.

## Configuration (config/config.toml)

Sous `[security]` :

- `mfa_required_for_roles = ["admin","grader"]`  
  Rôles pour lesquels MFA est **obligatoire** (défaut : admin+grader).

- `mfa_pre_session_ttl_minutes = 5`  
  Durée de vie d'une **pré-session MFA** (après mot de passe, avant OTP).

- `mfa_allow_disable = false`  
  Interdit les opérations qui **désactivent** MFA par défaut.  
  La commande CLI `admin mfa reset` nécessite `--force` pour admin/grader si `false`.

## Flux de connexion (admin / grader)

1. **Mot de passe** → création d'une `pre_mfa_session` (TTL court).
2. Si `mfa_enabled=0` → `mfa_next="setup"` (enrollment).
3. Si `mfa_enabled=1` → `mfa_next="verify"` (TOTP ou backup code).
4. Après succès → promotion en **session** (`sessions`) + cookie/session token.

## Backup codes

- Les codes de secours sont **affichés une seule fois** lors de l'enrollment.
- Le serveur ne stocke pas les codes en clair : `users.mfa_backup_codes_hash` contient un **hash** (pas de secrets exportables).

## Enforcements runtime

- Toute requête utilisant une **session** (`sessions`) pour un rôle MFA requis (admin/grader) avec `mfa_enabled=0` :
  - la session est supprimée best-effort,
  - réponse `423 LOCKED` avec `code="mfa_enroll_required"` et `details={"next":"setup"}` sur les routes backoffice.

## Reset MFA (ops — CLI uniquement)

Commande :

- `qcm_server admin mfa reset --user_id <ID> --force`

Effets :

- `users.mfa_*` remis à zéro (secret, backup codes, timestamps).
- toutes les `sessions` + `pre_mfa_sessions` du user sont supprimées.
- **audit_log** : event `mfa_reset`.

Garde-fou :

- si `security.mfa_allow_disable=false` et rôle admin/grader → nécessite `--force`.

## Limites

- MFA protège l'accès au backoffice, mais **n'empêche pas le phishing** (pas d'anti-phishing).
- Pas de synchronisation MFA entre environnements : ne pas réutiliser une configuration prod en dev/staging.
