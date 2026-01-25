# Checklist sécurité — Web App (XSS/CSP/CSRF/Session/Injection)

## XSS / DOM
- [ ] Aucune injection HTML non échappée (admin, grader, training, rendu d’items).
- [ ] Interdiction d’`innerHTML` sur contenu non strictement contrôlé (préférer `textContent`).
- [ ] Validation stricte des URLs média (same-origin si exigé).
- [ ] Vérifier les headers `Content-Type` corrects (anti MIME sniffing).

## CSP / Headers
- [ ] CSP stricte (pas de `unsafe-inline`, pas de `eval`), `frame-ancestors 'none'`.
- [ ] `X-Content-Type-Options: nosniff`
- [ ] `Referrer-Policy: strict-origin-when-cross-origin`
- [ ] `Strict-Transport-Security` en prod (TLS uniquement)
- [ ] `Permissions-Policy` restrictive (si configurée)

## CSRF
- [ ] Toutes les routes mutatrices protégées (CSRF token ou Fetch-Metadata + fallback origin).
- [ ] Rejeter les mutations via GET.
- [ ] En mode cookie : SameSite Strict/Lax selon besoin, `Secure` + `HttpOnly`.

## Auth / Sessions
- [ ] Session ID fort (CSPRNG), rotation à login, invalidation à logout.
- [ ] 1 session active / compte (EXAM) ; une nouvelle invalide l’ancienne.
- [ ] Prévenir session fixation : ne pas accepter session ID via URL.
- [ ] Bruteforce : rate limit (login + endpoints sensibles) + lockout progressif.

## Injection
- [ ] SQL : requêtes paramétrées uniquement.
- [ ] Path traversal : aucun accès fichiers par chemins utilisateur sans allowlist.
- [ ] SSRF : pas de fetch serveur vers URL utilisateur (ou allowlist stricte).

## Rate limit / DoS
- [ ] Rate limit côté proxy (nginx) et/ou côté app (tower).
- [ ] Limites taille body (`request_body_max_bytes`) effectives.
- [ ] Timeouts : read/write/idle raisonnables.

## Journalisation / audit
- [ ] Toute action critique journalisée avec `request_id`/horodatage serveur.
- [ ] Chaîne append-only (non réécriture) + export admin contrôlé.
