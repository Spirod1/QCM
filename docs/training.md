# Mode ENTRAÎNEMENT

## Principes

- Contient `correct_json` et `explanation` **uniquement** dans les tables `training_*`.
- Aucun endpoint EXAMEN ne lit ces tables (zéro jointure / conversion).

## Sessions

`POST /training/start` crée ou réutilise une session unique par `(user_id, deck_id, mode)`.

- mode `all` : toutes les questions du deck
- mode `mistakes` : uniquement les questions présentes dans `training_mistakes` pour ce user+deck

Si `mistakes` est vide : `order=[]` et `message="no_mistakes"`.

## Correction immédiate

`POST /training/answer` renvoie :

- `is_correct`
- `correct` (server truth)
- `explanation`
- `mistakes_remaining`

### Règle “refaire erreurs” (choix simple)

Quand `mode="mistakes"` et la réponse est correcte :

- la question est **supprimée** de `training_mistakes` pour ce `(user, deck, question)`.

Quand la réponse est fausse (tous modes) :

- upsert dans `training_mistakes` et `wrong_count += 1`.
