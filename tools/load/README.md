# Outils de charge (k6) — Step28

Ces scripts visent la validation CDC : **burst start**, **steady**, **soak**, **fin d’examen (seal)**.
Ils ne nécessitent aucune dépendance côté front et n’exposent **aucune bonne réponse** (choix aléatoires côté client).

## Prérequis
- `k6` installé (voir doc interne `16_k6_get_started.pdf`).
- Le serveur tourne (ex : `cargo run --release -- serve --config config/config.toml`).

## Variables d’environnement communes
- `BASE_URL` : base (ex. `http://127.0.0.1:8080`)
- Auth étudiants :
  - Option A (recommandée) : `USERS_CSV="u1:p1,u2:p2,..."`
  - Option B : `USERS_JSON_B64` = base64(JSON `[{ "username": "...", "password": "..." }, ... ]`)
  - Option C : `USERS_PREFIX`, `USERS_COUNT`, `PASSWORD` (génère `prefix{1..N}`)
- `EXAM_INDEX` : index dans `/public/exams` (défaut 0)

## Export des résultats
- JSON brut : `k6 run --out json=out.json <script.js>`
- Résumé console : intégré.
- (Option) Influx/Prometheus : à brancher selon votre stack d’observabilité (hors scope Step28).

## Scénarios
1) **Burst start** : login → public_exams → preopen → ready → unlock_window(0)  
   Script : `k6/burst_start.js`
2) **Steady** : boucle heartbeat + autosave (delta minimal, sous 64 KiB)  
   Script : `k6/steady.js`
3) **Soak** : session longue (heartbeat + autosave espacés)  
   Script : `k6/soak.js`
4) **Fin d’exam** : seal simultané (après ready)  
   Script : `k6/seal_finish.js`

## Exemples

Burst 1000 :
```bash
k6 run tools/load/k6/burst_start.js -e BASE_URL=http://127.0.0.1:8080 -e VUS=1000 -e DURATION=2m -e USERS_PREFIX=student -e USERS_COUNT=1000 -e PASSWORD=student
```

Steady 1000 (2 min) :
```bash
k6 run tools/load/k6/steady.js -e BASE_URL=http://127.0.0.1:8080 -e VUS=1000 -e DURATION=2m -e USERS_PREFIX=student -e USERS_COUNT=1000 -e PASSWORD=student
```

Soak (600 VU, 30 min) :
```bash
k6 run tools/load/k6/soak.js -e BASE_URL=http://127.0.0.1:8080 -e VUS=600 -e DURATION=30m -e USERS_PREFIX=student -e USERS_COUNT=600 -e PASSWORD=student
```

Seal 1000 :
```bash
k6 run tools/load/k6/seal_finish.js -e BASE_URL=http://127.0.0.1:8080 -e VUS=1000 -e DURATION=2m -e USERS_PREFIX=student -e USERS_COUNT=1000 -e PASSWORD=student
```

## Notes
- Les endpoints mutateurs exigent `X-Request-Id` (idempotency) et `X-Writer-Token` (enforcement multi-onglet).  
- Si `auth_mode=cookie`, adaptez les headers (cookies + CSRF).
