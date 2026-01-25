# Reverse-proxy TLS (Raspberry) — timeouts, keep-alive, tailles, headers

## Pourquoi un proxy TLS
- Terminer TLS (certificats, HTTP/2) sans toucher au serveur Rust.
- Appliquer des limites “edge” (taille body, timeouts) pour protéger le serveur.
- Stabiliser le comportement sous burst (démarrage cohorte) via backlogs/keep-alive.

## Topologie recommandée
```
Internet (HTTPS)  ->  Caddy/Nginx (TLS)  ->  127.0.0.1:8080 (qcm_server)
```

## Points de config incontournables
### 1) Origin / base_url (CDC)
`server.base_url` doit être **exactement** l’origin côté navigateur (ex: `https://qcm.example.org`).
Sinon, les contrôles d’origin/cookies peuvent échouer.

### 2) Keep-alive
Objectif : éviter la création/destruction de sockets sous charge.
- HTTP/2 côté client (TLS) : recommandé.
- Keep-alive upstream proxy→app : laisser activé.

### 3) Timeouts (baseline)
Ajuster pour :
- éviter les sockets “stuck” trop longtemps,
- ne pas couper les requêtes normales.

Baseline (proxy) :
- `read_timeout` ~ 30s
- `write_timeout` ~ 30s
- `idle_timeout` ~ 2m

⚠️ Si vous avez des endpoints “long polling”/streaming (non recommandé en EXAM), adapter.

### 4) Limite taille requête/body
Le serveur impose déjà un hard limit (par défaut 64 KiB via config).
Le proxy doit appliquer la **même** limite pour couper tôt.
- Caddy : `request_body { max_size 64KiB }`
- Nginx : `client_max_body_size 64k;`

### 5) Headers forward (logs + sécurité)
Assurer la présence de :
- `X-Forwarded-Proto`
- `X-Forwarded-Host`
- `X-Forwarded-For`
et conserver `Host` pour les checks côté serveur et les logs.

### 6) Headers sécurité (double couche)
Même si l’app les envoie déjà, une seconde couche au proxy est acceptable :
- `Strict-Transport-Security` (HSTS)
- `X-Content-Type-Options`
- `X-Frame-Options`
- `Referrer-Policy`
- `Permissions-Policy`

⚠️ CSP : à manipuler avec prudence (risque de casser le front). Si déjà géré côté app, éviter de dupliquer au proxy.

---

## Template Caddy
Voir : `artifacts/caddy/Caddyfile`

## Nginx (option)
Si vous préférez Nginx :
- timeouts : `proxy_read_timeout`, `proxy_send_timeout`
- keepalive upstream : `keepalive` dans `upstream` + `proxy_http_version 1.1`
- tailles : `client_max_body_size`
- limiter burst (optionnel) : `limit_req` (voir doc interne fournie côté repo si utilisée)

---

## Vérifs ops rapides
- `curl -I https://qcm.example.org/` : HSTS + headers présents.
- `ss -s` / `ss -tan` : sockets en TIME_WAIT / ESTAB sous charge.
- Proxy : erreurs 413/408 visibles si limites dépassées (doit être rare).
