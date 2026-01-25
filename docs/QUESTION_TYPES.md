# Types de Questions Avancés

Ce document décrit tous les types de questions supportés par le système QCM, incluant leurs structures de données, leur validation et leur utilisation.

## Vue d'ensemble

Le système supporte 8 types de questions différents :

1. **SCQ** - Single Choice Question (Question à choix unique)
2. **MCQ** - Multiple Choice Question (Question à choix multiples)
3. **TF** - True/False (Vrai/Faux)
4. **ORD** - Ordering (Mise en ordre)
5. **SHORT** - Short Answer (Réponse courte)
6. **MATCH** - Matching (Appariement)
7. **FILL** - Fill in the Blank (Texte à trous)
8. **NUMERIC** - Numeric Answer (Réponse numérique)

## 1. SCQ - Single Choice Question

### Description
Question avec un seul choix de réponse correct parmi plusieurs options.

### Format de Draft (création)
```json
{
  "type": "SCQ",
  "stem": "Quelle est la capitale de la France ?",
  "choices": [
    {"text": "Paris"},
    {"text": "Londres"},
    {"text": "Berlin"},
    {"text": "Madrid"}
  ],
  "answer": {
    "scq_index": 0
  },
  "explanation": "Paris est la capitale de la France depuis 987.",
  "tags": ["géographie", "Europe"],
  "weight_milli": 10000
}
```

### Format de Réponse Étudiant
```json
{
  "choice_id": "c_uuid-here"
}
```

### Calcul du Score
- Bonne réponse : 100% du poids
- Mauvaise réponse : 0%

## 2. MCQ - Multiple Choice Question

### Description
Question avec plusieurs choix corrects possibles. Score partiel basé sur les bonnes et mauvaises sélections.

### Format de Draft
```json
{
  "type": "MCQ",
  "stem": "Quels sont des langages de programmation ?",
  "choices": [
    {"text": "Python"},
    {"text": "HTML"},
    {"text": "JavaScript"},
    {"text": "CSS"}
  ],
  "answer": {
    "mcq_indices": [0, 2]
  },
  "explanation": "Python et JavaScript sont des langages de programmation. HTML et CSS sont des langages de balisage/style.",
  "tags": ["informatique", "programmation"],
  "weight_milli": 15000
}
```

### Format de Réponse Étudiant
```json
{
  "choice_ids": ["c_uuid-1", "c_uuid-2"]
}
```

### Calcul du Score
- Score = (bonnes sélections - mauvaises sélections) / nombre total de bonnes réponses
- Score minimum : 0%
- Score maximum : 100%

## 3. TF - True/False

### Description
Question binaire Vrai/Faux. Utilise automatiquement deux choix prédéfinis.

### Format de Draft
```json
{
  "type": "TF",
  "stem": "La Terre est plate.",
  "choices": [
    {"text": "Vrai"},
    {"text": "Faux"}
  ],
  "answer": {
    "tf_value": false
  },
  "explanation": "La Terre est une sphère (approximativement).",
  "tags": ["science", "astronomie"],
  "weight_milli": 5000
}
```

### Format de Réponse Étudiant
```json
{
  "choice_id": "c_uuid-here"
}
```

### Calcul du Score
- Bonne réponse : 100%
- Mauvaise réponse : 0%

## 4. ORD - Ordering

### Description
Question où l'étudiant doit ordonner des éléments dans le bon ordre (drag & drop).

### Format de Draft
```json
{
  "type": "ORD",
  "stem": "Ordonnez ces événements chronologiquement :",
  "choices": [
    {"text": "Révolution française"},
    {"text": "Première Guerre mondiale"},
    {"text": "Découverte de l'Amérique"},
    {"text": "Chute du mur de Berlin"}
  ],
  "answer": {
    "ord_indices": [2, 0, 1, 3]
  },
  "explanation": "1492, 1789, 1914, 1989",
  "tags": ["histoire"],
  "weight_milli": 20000
}
```

### Format de Réponse Étudiant
```json
{
  "ordered_ids": ["c_uuid-3", "c_uuid-1", "c_uuid-2", "c_uuid-4"]
}
```

### Calcul du Score
Score partiel basé sur le nombre de positions correctes :
- Score = (positions correctes / nombre total d'éléments) × 100%

## 5. SHORT - Short Answer

### Description
Question à réponse courte textuelle. Supporte plusieurs réponses acceptées avec options de sensibilité à la casse et gestion des espaces.

### Format de Draft
```json
{
  "type": "SHORT",
  "stem": "Qui a peint la Joconde ?",
  "choices": [],
  "answer": {
    "accepted_answers": ["Léonard de Vinci", "Leonardo da Vinci", "De Vinci"],
    "case_sensitive": false,
    "trim_whitespace": true
  },
  "explanation": "Léonard de Vinci a peint la Joconde entre 1503 et 1519.",
  "tags": ["art", "renaissance"],
  "weight_milli": 10000
}
```

### Format de Réponse Étudiant
```json
{
  "text": "Leonardo da Vinci"
}
```

### Calcul du Score
- Si la réponse correspond à une des réponses acceptées : 100%
- Sinon : 0%
- Options :
  - `case_sensitive`: Compare en tenant compte de la casse
  - `trim_whitespace`: Ignore les espaces au début/fin

## 6. MATCH - Matching

### Description
Question d'appariement où l'étudiant doit associer des éléments de gauche avec ceux de droite.

### Format de Draft
```json
{
  "type": "MATCH",
  "stem": "Associez chaque pays à sa capitale :",
  "choices": [
    {"text": "France"},
    {"text": "Allemagne"},
    {"text": "Italie"},
    {"text": "Paris"},
    {"text": "Berlin"},
    {"text": "Rome"}
  ],
  "answer": {
    "pairs": [
      {"left_index": 0, "right_index": 3},
      {"left_index": 1, "right_index": 4},
      {"left_index": 2, "right_index": 5}
    ]
  },
  "explanation": "France-Paris, Allemagne-Berlin, Italie-Rome",
  "tags": ["géographie"],
  "weight_milli": 15000
}
```

### Format de Réponse Étudiant
```json
{
  "pairs": [
    {"left_id": "c_uuid-1", "right_id": "c_uuid-4"},
    {"left_id": "c_uuid-2", "right_id": "c_uuid-5"}
  ]
}
```

### Calcul du Score
Score partiel basé sur le nombre de paires correctes :
- Score = (paires correctes / nombre total de paires) × 100%

## 7. FILL - Fill in the Blank

### Description
Texte à trous où l'étudiant doit compléter les blancs dans une phrase.

### Format de Draft
```json
{
  "type": "FILL",
  "stem": "La [BLANK_0] est la capitale de la [BLANK_1].",
  "choices": [],
  "answer": {
    "blanks": [
      {
        "accepted_answers": ["Paris"],
        "case_sensitive": false
      },
      {
        "accepted_answers": ["France"],
        "case_sensitive": false
      }
    ]
  },
  "explanation": "Paris est la capitale de la France.",
  "tags": ["géographie"],
  "weight_milli": 10000
}
```

### Format de Réponse Étudiant
```json
{
  "blanks": [
    {"blank_id": "blank_0", "value": "Paris"},
    {"blank_id": "blank_1", "value": "France"}
  ]
}
```

### Calcul du Score
Score partiel basé sur le nombre de blancs corrects :
- Score = (blancs corrects / nombre total de blancs) × 100%

## 8. NUMERIC - Numeric Answer

### Description
Question avec réponse numérique acceptant une tolérance (absolue ou en pourcentage).

### Format de Draft
```json
{
  "type": "NUMERIC",
  "stem": "Quelle est la valeur de π (pi) avec 2 décimales ?",
  "choices": [],
  "answer": {
    "value": 3.14,
    "tolerance": 0.01,
    "tolerance_type": "Absolute"
  },
  "explanation": "π ≈ 3.14159...",
  "tags": ["mathématiques"],
  "weight_milli": 10000
}
```

### Format de Draft avec Tolérance en Pourcentage
```json
{
  "type": "NUMERIC",
  "stem": "Quelle est approximativement la population de Paris (en millions) ?",
  "choices": [],
  "answer": {
    "value": 2.2,
    "tolerance": 10,
    "tolerance_type": "Percentage"
  },
  "explanation": "Paris compte environ 2.2 millions d'habitants.",
  "tags": ["géographie", "démographie"],
  "weight_milli": 10000
}
```

### Format de Réponse Étudiant
```json
{
  "value": 3.14
}
```

### Calcul du Score
- Si la valeur est dans la tolérance : 100%
- Sinon : 0%
- Types de tolérance :
  - `Absolute` : |valeur_étudiant - valeur_correcte| ≤ tolérance
  - `Percentage` : |valeur_étudiant - valeur_correcte| ≤ (|valeur_correcte| × tolérance / 100)

## Utilisation Frontend

### Inclusion des fichiers
```html
<link rel="stylesheet" href="/static/css/question-types.css">
<script src="/static/js/question-renderers.js"></script>
```

### Rendu d'une question
```javascript
const container = document.getElementById('question-container');
QuestionRenderers.render(question, container);
```

### Récupération de la réponse
```javascript
const answer = QuestionRenderers.getAnswer(question, container);
```

### Validation côté client
```javascript
const isValid = QuestionRenderers.validate(question, answer);
```

### Affichage de la correction
```javascript
QuestionRenderers.showCorrect(question, container, correctAnswer);
```

## Notes Importantes

1. **Poids** : Le `weight_milli` est en millièmes de points (10000 = 10 points)
2. **IDs** : Les choice IDs sont générés automatiquement lors de la création
3. **Validation** : La validation backend est indépendante de la validation frontend
4. **Scores partiels** : ORD, MCQ, MATCH et FILL supportent les scores partiels
5. **Compatibilité** : Tous les types sont rétrocompatibles avec le système existant

## Migration depuis l'ancien système

Les types SCQ, MCQ et TF existants continuent de fonctionner sans modification. Les nouveaux types peuvent être ajoutés progressivement sans impact sur les examens existants.
