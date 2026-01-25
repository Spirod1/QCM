# Grader analytics avancées

## Notion de session d’examen (run_id)

À chaque démarrage d’un examen par un admin (`POST /admin/exam/:exam_version_id/start`), le serveur crée une **session d’examen** dans la table `exam_runs` :

- `run_id` : UUID v4
- `exam_version_id`
- `started_at_ms`
- `closed_at_ms` (renseigné au `close`)
- `started_by_user_id`

Une `exam_version_id` peut avoir plusieurs runs successifs (plusieurs sessions).

## Assignation run_id aux tentatives

Quand un étudiant passe l’étape **READY** (démarrage effectif de la tentative), le serveur cherche le run actif :

`SELECT run_id FROM exam_runs WHERE exam_version_id=? AND closed_at_ms IS NULL ORDER BY started_at_ms DESC LIMIT 1`

Si trouvé, `attempts.run_id` est rempli (une seule fois).

## Capturer le temps par question

Le client envoie déjà `visible_q_index` dans les heartbeats. Le serveur enregistre **uniquement les changements** d’index :

- `attempts.last_visible_idx` (dernier index vu)
- `attempts.last_visible_change_ms` (timestamp du dernier changement)
- `attempt_qnav(attempt_id, seq, ts_ms, from_idx, to_idx)` : un événement par changement (best-effort, idempotent via `INSERT OR IGNORE`)

Aucun log massif : pas d’enregistrement de tous les heartbeats, uniquement les transitions.

## Endpoints correcteur

### Lister les sessions (runs)

`GET /grader/exam/:exam_version_id/sessions`

Retourne :
```json
[
  {"run_id":"...","started_at_ms":123,"closed_at_ms":456,"count_sealed":10}
]
```

### Analytics

`GET /grader/exam/:exam_version_id/analytics?cohort_id=...&run_id=...`

Paramètres optionnels :
- `cohort_id` : filtre la population aux membres de la cohorte
- `run_id` : filtre la population à la session (run) donnée

Les analytics sont calculées **uniquement** à partir des tentatives **scellées** (`SEALED` / `AUTO_SEALED`).

Ajouts principaux :
- **Heatmap** des choix (counts par choix)
- **Distracteur principal** (`most_common_wrong_choice_id`) pour SCQ/TF
- **Erreurs** (`wrong_count`, `total_count`, `wrong_rate_x10`)
- **Temps par question** (`timing: {count,p50_ms,p95_ms,p99_ms}`) reconstruit à partir de `attempt_qnav`

## UI correcteur

Le panneau correcteur se trouve dans :
- `public/static/app.js` → `renderGrader()`
- styles : `public/static/app.css`

Fonctionnement :
- champ `cohort_id` optionnel
- bouton **Charger sessions** (remplit le select `run_id`)
- bouton **Analytics** (affiche un résumé + un tableau par question avec heatmap)
