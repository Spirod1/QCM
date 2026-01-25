# Provisioning par cohorte (admin)

## CSV accepté

- Encodage: UTF-8
- Séparateur: virgule `,`
- Première ligne: **en-tête obligatoire** commençant par `username` (format recommandé) :

```
username,email,full_name
alice,alice@example.com,Alice Dupont
bob,bob@example.com,Bob Martin
```

Règles:
- `username` obligatoire (non vide, **sans espaces**, max 64 caractères).
- Les colonnes `email` et `full_name` sont acceptées mais **ignorées** (pas de champs DB associés dans cette étape).
- Lignes vides ignorées.
- Taille max du champ `csv` (body JSON) : 1_000_000 caractères.

## Endpoints ajoutés (router admin)

Tous ces endpoints sont sous `/admin/*` et protégés par la session admin (et CSRF en mode cookie).

### Créer une cohorte
`POST /admin/cohorts`
```json
{ "name": "TD1-2026" }
```
Réponse:
```json
{ "cohort_id": "...", "name": "TD1-2026" }
```

### Lister les cohortes
`GET /admin/cohorts`
Réponse:
```json
[{ "cohort_id": "...", "name": "TD1-2026", "count": 42 }]
```

### Lister les membres d’une cohorte
`GET /admin/cohorts/:cohort_id/members`
Réponse:
```json
[{ "user_id": 123, "username": "alice", "created_at_ms": 1700000000000, "disabled": false }]
```

### Import CSV (création / upsert)
`POST /admin/cohorts/:cohort_id/import_csv`
```json
{ "csv": "username,email,full_name\n...", "mode": "create_only|upsert" }
```

- `create_only`: crée uniquement les comptes STUDENT manquants; ignore ceux déjà existants.
- `upsert`: si `username` existe déjà (role=student), ajoute l’utilisateur à la cohorte (si pas déjà membre); sinon crée le compte puis l’ajoute.

Réponse:
```json
{
  "created": [{ "username": "alice", "temp_password": "..." }],
  "added_existing": ["bob"],
  "skipped_existing": ["carol"],
  "rows_total": 3
}
```

### (Optionnel) Désactiver / réactiver un utilisateur
`POST /admin/users/:user_id/disable`
```json
{ "disabled": true }
```

## Single-session (une seule session active par compte)

À chaque login réussi:
- suppression des sessions existantes de l’utilisateur:
  - `DELETE FROM sessions WHERE user_id = ?1`
  - `DELETE FROM pre_mfa_sessions WHERE user_id = ?1` (si présent)
- création de la nouvelle session (ou de la pre-session MFA pour admin/grader)

Effet: un 2e login sur le même compte invalide immédiatement la session précédente.

## UI (admin)

L’UI est dans:
- `public/static/app.js` → fonction `renderAdmin()`

Panneaux ajoutés:
- **Cohortes**: création, liste (select), chargement des membres + bouton activer/désactiver.
- **Import CSV étudiants**: textarea CSV, choix du mode, import, tableau des comptes créés, bouton de téléchargement CSV credentials.

Note: l’UI n’écrit pas les mots de passe temporaires dans la console.
