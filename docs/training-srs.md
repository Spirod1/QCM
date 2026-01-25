# Step18 — TRAINING SRS (Spaced Repetition) local-first (IndexedDB)

## Objectif
Ajouter au **mode TRAINING (decks serveur)** une révision **Spaced Repetition (SRS)** :
- **local-first** : l’état SRS est stocké **uniquement** dans IndexedDB (`qcm_training_*`), sans API serveur dédiée.
- **UX “Réviser maintenant”** : file du jour (dues + nouvelles), puis choix de qualité **Again / Hard / Good / Easy**.
- **EXAM inchangé** : aucune logique EXAM, anti-triche, unlock, purge, seal n’est modifiée dans cette étape.

## Où ça vit (important)
- Les données SRS sont dans les DB IndexedDB `qcm_training_*` (même préfixe que les decks locaux).
- **Aucun lien avec la purge EXAM** : aucune suppression/purge n’est ajoutée côté TRAINING.

---

## IndexedDB — Schéma (v2)

DB : `qcm_training_<user_storage_ns>` (ou `qcm_training_anonymous`)

### Object stores (nouveaux en v2)

#### `srs_cards` (état SRS pour decks serveur)
- **keyPath** : `card_id` (string)
- **Format `card_id`** : `${deck_id}:${question_id}`

Champs (min requis + extensions best-effort) :
- `card_id` (string)
- `deck_id` (string)
- `question_id` (string)
- `created_at_ms` (number)
- `updated_at_ms` (number)
- `due_at_ms` (number) — prochaine révision planifiée (ms epoch)
- `interval_days` (number) — intervalle courant en jours (peut être `0.5`)
- `ease_x1000` (number) — *ease factor* x1000 (ex: `2500` = 2.5)
- `lapses` (number)
- `streak` (number)
- `last_grade` (`"again"|"hard"|"good"|"easy"|null`)
- `last_seen_ms` (number|null)
- `seen_count` (number)
- `correct_count` (number)
- `tags` (array<string>, optionnel) — utile pour stats “tags faibles” (si disponibles)

Indexes (perf) :
- `deck_id` (non-unique)
- `due_at_ms` (non-unique)
- `deck_due` (composite) : `[deck_id, due_at_ms]` (non-unique)

#### `training_meta` (clé/valeur)
- **keyPath** : `k`
- Contient au minimum :
  - `schema_version` (v=2)
  - `daily_target` (v=20 par défaut)
  - `last_session_ms` (v mis à jour lors d’un grade SRS)

#### `training_events` (optionnel, journal léger)
- **keyPath** : `event_id` (autoIncrement)
- Évènements append-only best-effort (debug/stats), ex: `type="srs_grade"`.

---

## Algorithme SRS (SM-2 simplifié, 4 grades)

Constantes (code + doc) :
- `EASE_MIN_X1000 = 1300` (1.3)
- `EASE_MAX_X1000 = 3500` (3.5)
- `EASE_DEFAULT_X1000 = 2500` (2.5)

Grades :
- `again` / `hard` / `good` / `easy`

### Mise à jour du *ease* (x1000, clamp min/max)
- Again : `ease -= 200`
- Hard  : `ease -= 150`
- Good  : `ease += 0`
- Easy  : `ease += 150`

### Intervalles init (première planif)
Quand `interval_days <= 0` :
- Good → `interval_days = 1` jour
- Easy → `interval_days = 2` jours
- Hard → `interval_days = 0.5` jour (12h)
- Again → `interval_days = 0` et **due dans 10 minutes**

### Règle d’intervalle (révisions suivantes)
- Good : `interval_days = max(1, round(interval_days * ease))`
- Easy : `interval_days = max(1, round(interval_days * ease * 1.3))`
- Hard : `interval_days = max(1, round(interval_days * 1.2))`
- Again :
  - `interval_days = 0`
  - `due_at_ms = now + 10 minutes`
  - `lapses += 1`
  - `streak = 0`

### Compteurs
À chaque “grade” :
- `seen_count += 1`
- `correct_count += 1` si la réponse était correcte (`/training/answer` est la vérité serveur)

---

## UX — “Réviser maintenant” (decks serveur)

Sur **TRAINING → Decks serveur** :
- Les boutons existants restent inchangés : **Commencer**, **Refaire mes erreurs**.
- Ajout d’un bouton : **Réviser maintenant (SRS)**, activé seulement si IndexedDB est disponible.
- Affichage : `SRS: dues X • nouvelles Y`.

En session SRS :
1. Préparation :
   - création d’une session `/training/start` (mode `"all"`) pour obtenir `session_id` + ordre de questions
   - construction d’une file locale : **dues d’abord**, puis **nouvelles** jusqu’à `daily_target` (par défaut 20)
2. Pour chaque question :
   - réponse → `/training/answer` (feedback/explication comme en TRAINING)
   - l’utilisateur choisit : **Again / Hard / Good / Easy**
   - mise à jour de `srs_cards` (local) + passage à la suivante
3. Stats :
   - Dues maintenant / Dues aujourd’hui / Vues / Taux global
   - “Tags faibles” si tags disponibles (sinon fallback `no_tag`)

### Reset SRS
Dans la vue SRS, bouton **“Réinitialiser SRS”** :
- supprime **uniquement** les entrées `srs_cards` du deck (données locales),
- ne touche pas aux decks locaux, ni à l’EXAM.

---

## Limites (assumées / non traitées ici)
- Pas de synch multi-device (local-first).
- Les tags dépendent des données renvoyées par `/training/question` (fallback si absent).
- Cette étape rend la progression **durable localement**, sans optimisation/perf fine (à traiter dans une étape perf dédiée).
