# Sécurité des sessions (CDC Step22)

## Concepts

- **TTL (session_ttl_minutes)** : durée de vie maximale d'une session, même si active.
- **Idle timeout (session_idle_minutes)** : expiration si inactivité (now - last_seen_ms) > seuil.

Par défaut, l'idle timeout est appliqué aux rôles de `security.mfa_required_for_roles` (admin/grader) afin de ne pas impacter le flux EXAM des étudiants.

## Configuration (config/config.toml)

Sous `[security]` :

- `session_ttl_minutes` : TTL global (existant).
- `session_idle_minutes = 30` : idle timeout (minutes).
- `single_session_per_user = true` : 1 session active par user (existant, rendu explicite).

## Règles

- À chaque requête authentifiée, `sessions.last_seen_ms` est mis à jour.
- Si TTL ou idle dépassé :
  - suppression best-effort de la session,
  - réponse `401` (`code="session_expired"`) sur les routes sensibles backoffice, sinon comportement non bloquant (requête traitée comme non authentifiée).

## Cookies (mode auth_mode="cookie")

- Le cookie de session inclut :
  - `HttpOnly`
  - `SameSite=<config>`
  - `Secure` si configuré
  - `Max-Age=` cohérent avec le TTL (`session_ttl_minutes`)
- Les pré-sessions MFA utilisent un `Max-Age=` cohérent avec `mfa_pre_session_ttl_minutes`.

Note : `SameSite` n'est pas modifié par défaut (risque de casser certains déploiements).
