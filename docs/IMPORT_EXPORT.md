# CSV Import/Export pour QCM

Guide d'utilisation de la fonction import/export CSV pour les questionnaires à choix multiples (QCM).

## Vue d'ensemble

Le système QCM permet maintenant d'importer et d'exporter des questionnaires au format CSV, en complément du format JSON existant. Cette fonctionnalité facilite la création et l'édition de questionnaires dans des outils externes comme Excel, Google Sheets ou LibreOffice Calc.

## Format CSV

### Structure du fichier

Le fichier CSV doit contenir les colonnes suivantes dans cet ordre :

| Colonne | Description | Requis | Format |
|---------|-------------|--------|--------|
| `question_id` | Identifiant unique de la question | Non | Texte (ex: q1, q2) |
| `qtype` | Type de question | Oui | SCQ, MCQ, ou TF |
| `stem` | Énoncé de la question | Oui | Texte |
| `choice_a` | Choix A | Selon type | Texte |
| `choice_b` | Choix B | Selon type | Texte |
| `choice_c` | Choix C | Non | Texte |
| `choice_d` | Choix D | Non | Texte |
| `choice_e` | Choix E | Non | Texte |
| `correct_answer` | Réponse(s) correcte(s) | Oui | A-E ou A,C,E ou TRUE/FALSE |
| `explanation` | Explication de la réponse | Non | Texte |
| `tags` | Tags de la question | Non | Texte séparé par ; |
| `weight_milli` | Poids de la question en millièmes | Non | Nombre (défaut: 1000) |

### Types de questions

#### SCQ (Single Choice Question)
Question à choix unique. Une seule réponse correcte parmi les choix proposés.

**Exemple :**
```csv
question_id,qtype,stem,choice_a,choice_b,choice_c,choice_d,choice_e,correct_answer,explanation,tags,weight_milli
q1,SCQ,"Quelle est la capitale de la France ?","Paris","Londres","Berlin","Madrid","","A","Paris est la capitale de la France.","géographie;europe",1000
```

#### MCQ (Multiple Choice Question)
Question à choix multiples. Plusieurs réponses correctes possibles.

**Exemple :**
```csv
q2,MCQ,"Quels pays sont en Europe ?","France","Japon","Allemagne","Brésil","Italie","A,C,E","La France, l'Allemagne et l'Italie sont en Europe.","géographie;europe",1500
```

#### TF (True/False)
Question vrai/faux. Deux choix possibles.

**Exemple :**
```csv
q3,TF,"Le soleil est une étoile","Vrai","Faux","","","","TRUE","Le soleil est une étoile de type naine jaune.","astronomie;sciences",1000
```

### Format des réponses correctes

- **SCQ** : Une seule lettre (A, B, C, D ou E)
- **MCQ** : Plusieurs lettres séparées par des virgules (ex: A,C,E)
- **TF** : TRUE ou FALSE (accepte aussi T, F, 1, 0)

### Encodage

Le fichier CSV doit être encodé en **UTF-8** pour supporter les caractères accentués.

### Guillemets et caractères spéciaux

- Les cellules contenant des virgules ou des guillemets doivent être entourées de guillemets doubles
- Les guillemets doubles à l'intérieur d'une cellule doivent être doublés (`""`)

**Exemple :**
```csv
q4,SCQ,"Qui a dit ""Je pense, donc je suis"" ?","Descartes","Pascal","Voltaire","","","A","Citation célèbre de René Descartes.","philosophie",1000
```

## Export CSV

### Interface Web

1. Accédez à la liste des examens dans l'interface d'administration
2. Cliquez sur le bouton **"📊 Export CSV"** pour l'examen souhaité
3. Le fichier CSV sera téléchargé automatiquement

### API REST

**Endpoint :** `GET /admin/qcm/:exam_version_id/export?format=csv`

**Exemple :**
```bash
curl -X GET "https://votredomaine.com/admin/qcm/exam_abc123/export?format=csv" \
  -H "Cookie: session=..." \
  -o "qcm_export.csv"
```

**Paramètres :**
- `format` : Format d'export (`csv` ou `json`, défaut: `json`)

## Import CSV

### Interface Web

1. Accédez à la page d'import dans l'interface d'administration
2. Glissez-déposez votre fichier CSV dans la zone prévue ou cliquez pour sélectionner un fichier
3. Vérifiez l'aperçu des questions détectées
4. Corrigez les erreurs éventuelles affichées
5. Renseignez les métadonnées de l'examen :
   - Titre
   - Description (optionnelle)
   - Durée en millisecondes
   - Mode
6. Cliquez sur **"Confirmer l'import"**

### API REST

**Endpoint :** `POST /admin/qcm/import`

**Exemple :**
```bash
curl -X POST "https://votredomaine.com/admin/qcm/import" \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: votre-token" \
  -H "Cookie: session=..." \
  -d '{
    "title": "QCM de géographie",
    "description": "Questions sur les capitales européennes",
    "duration_ms": 1800000,
    "mode": "standard",
    "format": "csv",
    "data": "question_id,qtype,stem,choice_a,choice_b,choice_c,choice_d,choice_e,correct_answer,explanation,tags,weight_milli\nq1,SCQ,\"Quelle est la capitale de la France ?\",\"Paris\",\"Londres\",\"Berlin\",\"Madrid\",\"\",\"A\",\"Paris est la capitale.\",\"géographie\",1000"
  }'
```

**Corps de la requête :**
```json
{
  "title": "Titre de l'examen",
  "description": "Description optionnelle",
  "duration_ms": 1800000,
  "mode": "standard",
  "format": "csv",
  "data": "<contenu CSV>"
}
```

**Réponse en cas de succès :**
```json
{
  "success": true,
  "exam_version_id": "exam_abc123",
  "questions_imported": 10,
  "errors": []
}
```

**Réponse en cas d'erreur :**
```json
{
  "success": false,
  "exam_version_id": null,
  "questions_imported": 0,
  "errors": [
    {
      "line": 2,
      "field": "correct_answer",
      "message": "SCQ answer must be a single letter (A-E), got: ABC"
    }
  ]
}
```

## Validation et erreurs courantes

### Erreurs de format

| Erreur | Cause | Solution |
|--------|-------|----------|
| "Invalid qtype" | Type de question non reconnu | Utilisez SCQ, MCQ ou TF |
| "SCQ answer must be a single letter" | Réponse SCQ invalide | Utilisez une seule lettre (A-E) |
| "MCQ answer cannot be empty" | Pas de réponse correcte pour MCQ | Spécifiez au moins une lettre |
| "TF answer must be TRUE or FALSE" | Réponse TF invalide | Utilisez TRUE, FALSE, T, F, 1 ou 0 |
| "Missing field" | Colonne manquante | Vérifiez que toutes les colonnes requises sont présentes |
| "references non-existent choice" | Réponse référence un choix inexistant | Assurez-vous que les choix référencés existent |

### Bonnes pratiques

1. **Testez avec un petit fichier** : Commencez par importer un fichier avec 2-3 questions pour valider le format
2. **Utilisez le modèle** : Téléchargez le fichier modèle (`public/static/templates/qcm_template.csv`) comme point de départ
3. **Vérifiez l'encodage** : Sauvegardez toujours en UTF-8
4. **Évitez les formules Excel** : Utilisez uniquement du texte brut
5. **Validez les réponses** : Vérifiez que chaque lettre de réponse correspond bien à un choix existant
6. **Limitez les choix** : Maximum 5 choix par question (A à E)

## Conversion entre formats

### JSON vers CSV

Exportez un examen existant au format CSV pour l'éditer dans un tableur.

### CSV vers JSON

Le système convertit automatiquement le CSV en format JSON lors de l'import.

## Limites

- **Nombre maximum de questions** : 5000 par fichier
- **Nombre maximum de choix** : 5 par question (A à E)
- **Taille maximale du fichier** : 5 Mo
- **Encodage** : UTF-8 uniquement

## Support

Pour toute question ou problème :
- Consultez les exemples dans `/public/static/templates/qcm_template.csv`
- Vérifiez les messages d'erreur lors de l'import
- Contactez l'équipe de support si nécessaire

## Changelog

### Version 1.0 (2024)
- Ajout de l'export CSV
- Ajout de l'import CSV avec validation
- Support des types SCQ, MCQ et TF
- Interface de drag & drop pour l'import
- Aperçu des questions avant import
