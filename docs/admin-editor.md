# Admin editor (Apple‑grade)

Ce repo propose maintenant un éditeur **guidé** de QCM (draft) dans l’espace Admin, avec prévisualisation fidèle et import/export.

## Où ça se trouve (UI)

- Front : `public/static/app.js` → `renderAdmin()`
- L’UI affiche un panneau **« Éditeur de draft (guidé) »** :
  - liste des drafts
  - bouton **Éditer** (éditeur guidé + preview)
  - bouton **Publier** (workflow existant conservé)
  - import/export JSON

## Endpoints ajoutés (Admin only)

- `GET /admin/exams`
  - liste des drafts (table `exams`) : `{exam_id,title,updated_at_ms,version_count,latest_exam_version_id}`

- `GET /admin/exam/:exam_version_id/draft`
  - retourne un draft structuré (éditeur) :
  - réponse : `{ exam_id, title, duration_ms, settings, items }`
  - Note : `:exam_version_id` accepte aussi directement un `exam_id` (fallback), pour simplifier l’usage.

- `POST /admin/exam/:exam_version_id/draft`
  - body = draft complet `{title,duration_ms,settings,items}`
  - valide strictement puis sauvegarde (dans `exams.draft_json`)

- `POST /admin/exam/:exam_version_id/draft/validate`
  - valide le draft sauvegardé côté serveur
  - réponse : `{ ok: true }` ou `{ ok:false, errors:[...] }`

- `GET /admin/exam/:exam_version_id/export_draft.json`
  - télécharge un export JSON (format stable) : `qcm-exam-draft-v1`

- `POST /admin/exam/import_draft`
  - body : `{ "exam_version_id": null|"...", "json": "<texte JSON>" }`
  - crée un **nouveau** draft (nouvelle row `exams`) après validation
  - réponse : `{ exam_id, exam_version_id }` (dans cette implémentation, `exam_version_id` = `exam_id` pour compat)

## Format Import/Export : `qcm-exam-draft-v1`

Export :
```json
{
  "format": "qcm-exam-draft-v1",
  "draft": {
    "title": "TD1",
    "duration_ms": 1800000,
    "settings": {
      "question_order_random": true,
      "score_visible_to_student": false
    },
    "items": [
      {
        "qtype": "SCQ",
        "stem": "Question…",
        "choices": [{"id":"...","text":"A"}, {"id":"...","text":"B"}],
        "correct": {"choice_id":"..."},
        "explanation": "optionnel (max 8k)",
        "tags": ["tag1","tag2"],
        "weight_milli": 10000
      }
    ]
  }
}
```

`correct` selon le type :
- SCQ : `{ "choice_id": "..." }`
- MCQ : `{ "choice_ids": ["...","..."] }`
- TF  : `{ "value": true|false }`

## Validations (serveur)

- `title` non vide, max 200
- `items` >= 1, max 5000
- `stem` non vide, max 32000
- SCQ/MCQ : 2..12 choix, ids uniques, textes non vides
- SCQ : exactement 1 correct (par `choice_id`)
- MCQ : >=1 correct
- TF : exactement 2 choix + `correct.value` bool
- `explanation` optionnelle, max 8000

Les erreurs sont renvoyées sous la forme :
`[{ path:"items[3].choices[1].text", code:"empty", message:"..." }, ...]`

## Workflow Publish/Start/Close

Le workflow existant reste inchangé :
- le draft est toujours stocké dans `exams.draft_json`
- **Publier** continue d’utiliser ce draft comme source pour créer une `exam_versions`

