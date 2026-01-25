# Admin UI - Guide d'utilisation

Ce document décrit l'utilisation de l'interface d'administration complète du système QCM.

## Vue d'ensemble

L'interface d'administration fournit des outils complets pour gérer :
- Les aménagements d'accessibilité pour les utilisateurs (CDC §28)
- Les sessions d'examen (CDC §4)
- Les liens d'accès pour l'inscription (CDC §1)

## 1. Éditeur d'aménagements (Accommodations Editor)

### Description
L'éditeur d'aménagements permet de configurer des adaptations pour les utilisateurs ayant des besoins spécifiques (handicap, dyslexie, etc.).

### Fonctionnalités

#### Temps supplémentaire
- **Multiplicateur de temps** : Ajuster le temps disponible de 0.5x à 4x
  - 1.0x = temps normal
  - 1.5x = +50% de temps (tiers-temps)
  - 2.0x = double temps
- **Temps supplémentaire fixe** : Ajouter de 0 à 120 minutes supplémentaires

#### Options d'accessibilité
- **Grande police** : Affichage avec police agrandie (150%)
- **Contraste élevé** : Mode de contraste élevé pour faciliter la lecture
- **Optimisé lecteur d'écran** : Optimisations ARIA pour les lecteurs d'écran

#### Notes administratives
- Champ de notes (1000 caractères max)
- Visible uniquement par les administrateurs
- Permet de documenter les certificats médicaux, justificatifs, etc.

### Utilisation

```javascript
// Ouvrir l'éditeur pour un utilisateur
AccommodationsEditor.open('user-id-123');

// L'éditeur charge automatiquement les aménagements existants
// et permet de les modifier ou de les supprimer
```

### Interface
- Bouton **Enregistrer** : Sauvegarde les modifications
- Bouton **Supprimer** : Supprime tous les aménagements
- Bouton **Annuler** : Ferme sans sauvegarder

### API Backend attendue
- `GET /admin/users/:id/accommodations` - Récupérer les aménagements
- `PUT /admin/users/:id/accommodations` - Mettre à jour
- `DELETE /admin/users/:id/accommodations` - Supprimer

---

## 2. Gestionnaire de sessions (Runs Manager)

### Description
Le gestionnaire de sessions permet de planifier et gérer les sessions d'examen pour les cohortes d'étudiants.

### Fonctionnalités

#### Liste des sessions
- Affichage de toutes les sessions avec leur statut
- Filtrage par statut (Programmé, Ouvert, Fermé, Annulé)
- Filtrage par examen
- Informations : examen, cohorte, dates, nombre de participants

#### Statuts de session
- **📅 Programmé** : Session planifiée mais pas encore ouverte
- **🟢 Ouvert** : Session en cours, les étudiants peuvent y accéder
- **🔴 Fermé** : Session terminée
- **❌ Annulé** : Session annulée

#### Création de session
- Titre de la session
- Sélection de l'examen
- Sélection de la cohorte
- Date/heure de début et de fin
- Options :
  - Ouverture automatique à l'heure de début
  - Fermeture automatique à l'heure de fin
  - Autorisation des retardataires avec délai de grâce (0-60 minutes)

#### Actions disponibles

**Pour les sessions programmées :**
- ▶ Ouvrir : Ouvrir la session immédiatement
- ✏️ Modifier : Éditer les paramètres
- 🗑️ Supprimer : Supprimer la session

**Pour les sessions ouvertes :**
- ⏹ Fermer : Fermer la session
- ❌ Annuler : Annuler (interrompt les participants en cours)

**Pour toutes les sessions :**
- 📊 Détails : Voir les détails et résultats

### Utilisation

```javascript
// Initialiser le gestionnaire
RunsManager.init();

// Ouvrir le modal de création
RunsManager.openCreateModal();

// Ouvrir une session immédiatement
RunsManager.openRun('run-id-123');

// Fermer une session
RunsManager.closeRun('run-id-123');
```

### API Backend attendue
- `GET /admin/runs` - Liste des sessions (avec filtres)
- `POST /admin/runs` - Créer une session
- `POST /admin/runs/:id/open` - Ouvrir une session
- `POST /admin/runs/:id/close` - Fermer une session
- `POST /admin/runs/:id/cancel` - Annuler une session

---

## 3. Gestionnaire de liens d'accès (Access Manager)

### Description
Le gestionnaire de liens d'accès permet de créer des liens d'inscription temporaires pour faciliter l'ajout d'utilisateurs.

### Fonctionnalités

#### Liste des liens
- Affichage de tous les liens avec leur statut
- Code court (6 caractères) ou token complet
- Informations : cohorte, utilisations, expiration
- Statuts :
  - ✓ Actif : Lien utilisable
  - ⏰ Expiré : Date d'expiration dépassée
  - 🔢 Max atteint : Nombre maximum d'utilisations atteint

#### Création de lien
- **Cohorte** (optionnel) : Les nouveaux utilisateurs seront automatiquement ajoutés
- **Nombre max d'utilisations** : Limiter le nombre de fois que le lien peut être utilisé
- **Date d'expiration** : Définir une date/heure d'expiration
- **Code court** : Générer un code de 6 caractères facile à partager

#### Actions disponibles
- 📋 Copier : Copier le lien complet dans le presse-papiers
- 📱 QR Code : Afficher un QR code pour scanner le lien
- 🗑️ Révoquer : Rendre le lien inutilisable

#### Modal de confirmation
Après création, un modal affiche :
- Le lien complet
- Le code court (si généré)
- Bouton de copie rapide

### Utilisation

```javascript
// Initialiser le gestionnaire
AccessManager.init();

// Ouvrir le modal de création
AccessManager.openCreateModal();

// Copier un lien
AccessManager.copyLink('token-abc123');

// Afficher le QR code
AccessManager.showQR('token-abc123');

// Révoquer un lien
AccessManager.revokeLink('link-id-456');
```

### Format du lien
- Lien complet : `https://example.com/join/token-abc123`
- Code court : `ABC123` (redirige vers le lien complet)

### API Backend attendue
- `GET /admin/access-links` - Liste des liens
- `POST /admin/access-links` - Créer un lien
- `DELETE /admin/access-links/:id` - Révoquer un lien

---

## 4. Utilitaires communs

Le fichier `admin-utils.js` fournit des fonctions utilitaires utilisées par tous les composants :

### Fonctions disponibles

#### `escapeHtml(text)`
Échappe le HTML pour prévenir les injections XSS.
```javascript
const safe = escapeHtml(userInput);
```

#### `getCsrfToken()`
Récupère le token CSRF pour les requêtes POST/PUT/DELETE.
```javascript
const token = getCsrfToken();
```

#### `showToast(message, type)`
Affiche une notification temporaire.
```javascript
showToast('✅ Opération réussie');
showToast('❌ Erreur', 'error');
```

#### `refreshUserList()`
Rafraîchit la liste des utilisateurs (si disponible).
```javascript
refreshUserList();
```

---

## 5. Styles et apparence

Le fichier `admin-ui.css` fournit les styles pour tous les composants :

### Composants stylisés

#### Modals
- Overlay semi-transparent
- Modal centré avec fond blanc
- Header, body, footer bien définis
- Bouton de fermeture (×)
- Responsive (90% de largeur sur mobile)

#### Cards (Cartes)
- Cartes pour les sessions et liens
- Effet de survol (légère élévation)
- Actions en bas de carte
- Header avec titre et badge de statut

#### Badges
- Différentes couleurs selon le statut
- Success (vert), Info (bleu), Warning (jaune), Danger (rouge), Secondary (gris)

#### Formulaires
- Form-group avec label et input
- Form-row pour grille 2 colonnes
- Checkbox-group pour cases à cocher
- Help-text pour texte d'aide

#### Toast notifications
- Position fixe en bas à droite
- Animation de slide-in
- Disparaît automatiquement après 3s
- Différents types (success, error)

### Personnalisation

Les composants utilisent des classes CSS standard qui peuvent être personnalisées :
- `.modal-overlay`, `.modal`, `.modal-header`, `.modal-body`, `.modal-footer`
- `.run-card`, `.access-card`
- `.badge`, `.badge-success`, `.badge-info`, etc.
- `.form-group`, `.form-row`, `.checkbox-group`
- `.toast`, `.toast.error`

---

## 6. Intégration

### Ordre de chargement des scripts

Dans `index.html`, les scripts doivent être chargés dans cet ordre :

```html
<!-- Utilitaires d'abord -->
<script defer src="/static/js/admin-utils.js"></script>

<!-- Puis les modules admin -->
<script defer src="/static/js/admin-accommodations.js"></script>
<script defer src="/static/js/admin-runs.js"></script>
<script defer src="/static/js/admin-access.js"></script>
```

### Ordre de chargement des styles

```html
<!-- Styles de base -->
<link rel="stylesheet" href="/static/css/admin.css">

<!-- Styles des nouveaux composants -->
<link rel="stylesheet" href="/static/css/admin-ui.css">
```

---

## 7. Sécurité

### Mesures de sécurité implémentées

1. **Échappement HTML** : Toutes les entrées utilisateur sont échappées
2. **CSRF Protection** : Token CSRF inclus dans toutes les requêtes modifiantes
3. **Validation client** : Validation des formulaires avant envoi
4. **Confirmations** : Dialogues de confirmation pour actions destructives

### Points d'attention

- Les tokens CSRF doivent être fournis par le backend via `<meta name="csrf-token">`
- L'authentification et l'autorisation sont gérées côté serveur
- Les composants ne stockent pas de données sensibles côté client

---

## 8. Accessibilité

### Fonctionnalités d'accessibilité

- Sémantique HTML correcte
- Labels associés aux inputs
- Navigation au clavier supportée
- Gestion du focus dans les modals
- Messages d'aide (help-text)
- Support des lecteurs d'écran

### Aménagements disponibles

Les aménagements peuvent être configurés pour :
- Augmenter le temps disponible
- Agrandir la police
- Améliorer le contraste
- Optimiser pour les lecteurs d'écran

---

## 9. Compatibilité navigateurs

### Navigateurs supportés
- Chrome/Edge 90+
- Firefox 88+
- Safari 14+

### Technologies utilisées
- ES6+ (const, let, arrow functions, template literals)
- Async/await
- Fetch API
- DOM moderne

---

## 10. Dépannage

### Problèmes courants

**Les modules ne s'initialisent pas**
- Vérifier la console du navigateur pour les erreurs
- S'assurer que `admin-utils.js` est chargé en premier
- Vérifier que les scripts sont chargés avec `defer`

**Les styles ne s'appliquent pas**
- Vérifier que `admin-ui.css` est chargé après `admin.css`
- Vider le cache du navigateur
- Vérifier la console pour erreurs 404

**Les appels API échouent**
- Vérifier que le backend implémente les endpoints
- Vérifier le token CSRF
- Vérifier les CORS si applicable
- Regarder les erreurs dans la console réseau

**Les modals ne se ferment pas**
- S'assurer que les event listeners sont attachés
- Vérifier qu'il n'y a pas de conflit avec d'autres scripts
- Essayer de cliquer sur le fond (overlay) ou le bouton ×

---

## 11. Exemples d'utilisation

### Exemple 1 : Configurer des aménagements

```javascript
// 1. L'utilisateur clique sur "Aménagements" pour un étudiant
// 2. Le système ouvre l'éditeur
AccommodationsEditor.open('user-123');

// 3. L'administrateur configure :
// - Multiplicateur : 1.5x (tiers-temps)
// - Temps supplémentaire : 30 minutes
// - Grande police : activée
// - Notes : "Dyslexie, certificat du 01/01/2026"

// 4. L'administrateur clique sur "Enregistrer"
// 5. Le système envoie les données au backend
// 6. Un toast de confirmation s'affiche
```

### Exemple 2 : Créer une session d'examen

```javascript
// 1. L'utilisateur clique sur "+ Nouvelle session"
RunsManager.openCreateModal();

// 2. L'administrateur remplit :
// - Titre : "Session Janvier 2026"
// - Examen : "Mathématiques L1"
// - Cohorte : "L1 Groupe A"
// - Début : 25/01/2026 09:00
// - Fin : 25/01/2026 11:00
// - Options : Auto-open/close activés, retardataires 15min

// 3. L'administrateur clique sur "Créer la session"
// 4. La session apparaît dans la liste avec le statut "Programmé"
// 5. À 09:00, elle s'ouvre automatiquement
```

### Exemple 3 : Créer un lien d'accès

```javascript
// 1. L'utilisateur clique sur "+ Nouveau lien"
AccessManager.openCreateModal();

// 2. L'administrateur configure :
// - Cohorte : "L1 Groupe B"
// - Max utilisations : 30
// - Expiration : 31/01/2026 23:59
// - Code court : activé

// 3. L'administrateur clique sur "Créer"
// 4. Un modal affiche le lien et le code court
// 5. L'administrateur peut copier ou afficher le QR code
// 6. Le lien est partagé avec les étudiants
```

---

## 12. Support

Pour toute question ou problème :
1. Consulter cette documentation
2. Vérifier les logs du navigateur (Console)
3. Vérifier les logs du serveur backend
4. Contacter l'équipe de développement

---

## Licence

Même licence que le projet principal.
