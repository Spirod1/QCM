# Training local-first (IndexedDB) — Decks personnels + Spaced Repetition

## Objectif
Permettre aux étudiants de créer et gérer des **decks personnels** pour l’entraînement, stockés **uniquement côté client** (IndexedDB).  
Aucune synch serveur : **zéro donnée perso training envoyée au backend**.

## Stockage
- Base IndexedDB :
  - Nom : `qcm_training_<user_storage_ns>`  
  - Fallback : `qcm_training_anonymous` (avant login), puis migration best-effort vers `qcm_training_<user_storage_ns>` après login.
- Stores (IndexedDB v1) :
  1) `decks` (keyPath `deck_id`) : `{deck_id,title,created_at_ms,updated_at_ms}`
  2) `cards` (keyPath `card_id`) + indexes `deck_id`, `due_at_ms`

Le code est dans :
- `public/static/idb_training.js` (module IndexedDB)
- UI dans `public/static/app.js` (`renderTraining` onglet **Mes decks (local)**)

## UI
Dans **Entraînement** :
- Onglet **Decks serveur** : inchangé (endpoints `/training/...` existants).
- Onglet **Mes decks (local)** :
  - créer / éditer / supprimer deck
  - ajouter / éditer / supprimer cartes
  - importer/exporter JSON
  - réinitialiser le planning SR
  - étudier : modes *dues*, *nouvelles*, *erreurs récentes*

## Spaced repetition (SM-2 simplifié)
Après réponse, feedback immédiat + 4 boutons qualité :
- Encore → grade 1
- Difficile → grade 3
- OK → grade 4
- Facile → grade 5

Mise à jour SR :
- si grade < 3 :
  - `lapses += 1`
  - `reps = 0`
  - `interval_days = 1`
  - `due_at_ms = now + 10 minutes` (ré-apprentissage rapide)
- sinon :
  - si `reps == 0` → `interval_days = 1`
  - si `reps == 1` → `interval_days = 6`
  - sinon → `interval_days = round(interval_days * ease)`
  - `ease = max(1.3, ease + (0.1 - (5-grade)*(0.08 + (5-grade)*0.02)))`
  - `reps += 1`
  - `due_at_ms = now + interval_days * 86400000`
- `last_review_ms = now`, `last_grade = grade`

## Sélection des cartes à étudier
- **Aujourd’hui (dues)** : cartes dues (`due_at_ms <= now`) + nouvelles (`reps==0`), tri par `due_at_ms`.
- **Nouvelles** : `reps==0`.
- **Erreurs récentes** : `last_grade < 3` dans les dernières 48h (fallback : `lapses>0`).

## Import / Export JSON
Export stable :
```json
{
  "format": "qcm-training-deck-v1",
  "deck": { "deck_id": "...", "title": "...", "created_at_ms": 0, "updated_at_ms": 0 },
  "cards": [ ... ]
}
```

Import :
- Limite : **max 2000 cartes**.
- Si `deck_id` existe :
  - **Fusionner** : ajoute les cartes (si collision `card_id`, un nouveau `card_id` est généré).
  - **Remplacer** : supprime les cartes du deck puis importe.
