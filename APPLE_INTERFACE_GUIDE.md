# 🍎 Apple-Grade Interface - Guide d'utilisation

## 🎯 Vue d'ensemble

Cette interface Apple-grade a été conçue avec la contrainte absolue de **2 clics maximum** pour toute action. Elle suit scrupuleusement les Apple Human Interface Guidelines (HIG) pour offrir une expérience utilisateur intuitive et professionnelle.

## 📁 Structure des fichiers

### CSS (Design System)
```
public/static/css/
├── apple-design-system.css     # Variables, reset, base styles
├── apple-components.css        # Boutons, cards, forms, modals
├── apple-layouts.css           # Layouts de pages et dashboards
├── apple-animations.css        # Transitions et micro-interactions
├── error-toast.css             # Système d'erreurs détaillé
├── media-upload.css            # Zones de drag & drop
└── dark-mode.css               # Support du mode sombre
```

### JavaScript (Modules)
```
public/static/js/
├── apple-interactions.js       # Micro-interactions et feedback
├── dashboard-admin.js          # Dashboard administrateur
├── dashboard-student.js        # Dashboard étudiant
├── dashboard-grader.js         # Dashboard correcteur
├── exam-interface.js           # Interface d'examen
├── form-validation.js          # Validation de formulaires
└── media-preview.js            # Gestion des médias
```

## 🎨 Design System

### Couleurs Apple
```css
--apple-blue: #007AFF      /* Actions principales */
--apple-green: #34C759     /* Succès */
--apple-red: #FF3B30       /* Erreurs */
--apple-orange: #FF9500    /* Avertissements */
--apple-yellow: #FFCC00    /* Attention */
```

### Typographie
- **Font Stack:** -apple-system, SF Pro Display, SF Pro Text
- **Tailles:** de 11px (caption) à 34px (largeTitle)
- **Grille:** 8pt pour les espacements

### Composants
- **Boutons:** 50px minimum de hauteur (touch-friendly)
- **Border Radius:** 12-16px
- **Transitions:** cubic-bezier(0.25, 0.1, 0.25, 1)
- **Ombres:** 4 niveaux (sm, md, lg, xl)

## 🚀 Workflows (2 clics max)

### Pour l'Administrateur
1. **Créer un QCM**
   - Dashboard → "+ Nouveau QCM" (2 clics)
   
2. **Ajouter une question**
   - Bouton flottant "+" (1 clic)
   
3. **Uploader un média**
   - Drag & Drop (1 clic)
   
4. **Lancer un examen**
   - Dashboard → "Lancer" (2 clics)

### Pour l'Étudiant
1. **Commencer un examen**
   - Bouton "Commencer" (1 clic)
   
2. **Répondre à une question**
   - Clic sur la réponse (1 clic)
   
3. **Voir les résultats**
   - Dashboard → "Résultats" (2 clics)

### Pour le Correcteur
1. **Corriger un examen**
   - Dashboard → "Continuer la correction" (2 clics)
   
2. **Voir les résultats**
   - Dashboard → "Résultats" (2 clics)
   
3. **Exporter les données**
   - Résultats → "Exporter" (2 clics)

## 📱 Utilisation des Dashboards

### Dashboard Admin
```javascript
// Initialiser le dashboard admin
const container = document.getElementById('app');
DashboardAdmin.init(container);
```

**Fonctionnalités:**
- Hero section avec action principale
- Grille de statistiques (QCMs, Examens, Étudiants)
- Liste des QCMs récents
- Zone de drop rapide pour les fichiers

### Dashboard Étudiant
```javascript
// Initialiser le dashboard étudiant
const container = document.getElementById('app');
DashboardStudent.init(container);
```

**Fonctionnalités:**
- Examen à venir mis en avant
- Modules d'entraînement avec progression
- Résultats récents avec scores
- Démarrage en 1 clic

### Dashboard Correcteur
```javascript
// Initialiser le dashboard correcteur
const container = document.getElementById('app');
DashboardGrader.init(container);
```

**Fonctionnalités:**
- Examens à corriger avec progression
- Analytics visuels (graphiques)
- Export des résultats

## 🎬 Animations et Interactions

### Micro-interactions
```javascript
// Afficher une notification
AppleInteractions.showToast('Message', 'success', 3000);

// Animer l'entrée d'un élément
AppleInteractions.animateIn(element, 'fade-in');

// Afficher un spinner
const spinner = AppleInteractions.showSpinner(container);

// Feedback haptique
AppleInteractions.hapticFeedback('medium');
```

### Animations disponibles
- `fade-in` / `fade-out`
- `slide-in-bottom` / `slide-out-bottom`
- `slide-in-top` / `slide-in-left` / `slide-in-right`
- `scale-in` / `scale-out`
- `zoom-in`
- `bounce` / `shake` / `pulse`

## 📁 Upload de Médias

### Drag & Drop
```javascript
// La zone de drop est automatiquement initialisée
// Glissez simplement vos fichiers !
```

**Formats supportés:**
- **Images:** PNG, JPG, GIF, WebP, SVG (max 10MB)
- **Vidéos:** MP4, WebM, OGG (max 100MB)
- **Audio:** MP3, WAV, OGG (max 20MB)

### Preview
```javascript
// Afficher un aperçu
const preview = MediaPreview.render(media, {
  showActions: true,
  onView: (media) => MediaPreview.showModal(media),
  onRemove: (media) => deleteMedia(media.id)
});
container.appendChild(preview);
```

## ⚠️ Gestion des Erreurs

### Codes d'erreur standardisés
```
MEDIA_UNSUPPORTED    - Type de fichier non supporté
MEDIA_TOO_LARGE      - Fichier trop volumineux
MEDIA_NO_FILE        - Aucun fichier fourni
MEDIA_UPLOAD_FAILED  - Échec de l'upload
```

### Afficher une erreur
```javascript
// Via les interactions
AppleInteractions.showToast('Message d\'erreur', 'error', 5000);

// Via un toast personnalisé
const toast = document.createElement('div');
toast.className = 'error-toast toast-error';
// ... structure du toast
document.body.appendChild(toast);
```

## 🌓 Dark Mode

### Activation automatique
Le mode sombre s'active automatiquement selon les préférences système.

### Toggle manuel
```html
<button class="theme-toggle" id="theme-toggle">
  <div class="theme-toggle-slider">
    <span class="theme-toggle-icon-light">☀️</span>
    <span class="theme-toggle-icon-dark">🌙</span>
  </div>
</button>

<script>
document.getElementById('theme-toggle').addEventListener('click', () => {
  const root = document.documentElement;
  const current = root.getAttribute('data-theme');
  root.setAttribute('data-theme', current === 'dark' ? 'light' : 'dark');
});
</script>
```

## ✅ Validation de Formulaires

### Utilisation
```html
<form id="my-form">
  <input 
    type="text" 
    name="email" 
    data-validate="required|email"
    placeholder="Email"
  />
  <input 
    type="password" 
    name="password" 
    data-validate="required|min:8|password"
    placeholder="Mot de passe"
  />
  <button type="submit">Envoyer</button>
</form>

<script>
FormValidation.initLiveValidation(document.getElementById('my-form'));
</script>
```

### Règles disponibles
- `required` - Champ requis
- `email` - Format email valide
- `min:X` - Minimum X caractères
- `max:X` - Maximum X caractères
- `numeric` - Nombre uniquement
- `alpha` - Lettres uniquement
- `password` - Mot de passe fort
- `match:fieldId` - Doit correspondre à un autre champ

## 🎓 Exemples Complets

### Créer un examen complet
```javascript
// 1. Initialiser l'interface examen
const container = document.getElementById('app');
ExamInterface.init(container, examId);

// 2. L'interface se charge automatiquement
// 3. L'étudiant peut répondre aux questions
// 4. Timer démarre automatiquement
// 5. Soumission en 1 clic
```

### Page de demo
Ouvrez `public/demo.html` dans votre navigateur pour voir tous les composants et interactions en action.

## 📊 Performance

- **CSS Total:** ~60KB (non compressé)
- **JS Total:** ~80KB (non compressé)
- **Chargement:** Lazy loading pour les médias
- **Animations:** Optimisées avec GPU (transform, opacity)
- **Dark Mode:** Pas de flash (variables CSS)

## ♿ Accessibilité

- Cibles tactiles 44x44px minimum
- Navigation clavier complète
- Labels ARIA appropriés
- Contraste WCAG AA
- Support reduced-motion
- Screen reader friendly

## 🌐 Compatibilité

- Chrome 90+
- Firefox 88+
- Safari 14+
- Edge 90+
- iOS Safari 14+
- Android Chrome 90+

## 🔧 Dépannage

### Les styles ne s'appliquent pas
Vérifiez que tous les fichiers CSS sont bien chargés dans index.html :
```html
<link rel="stylesheet" href="/static/css/apple-design-system.css">
<link rel="stylesheet" href="/static/css/apple-components.css">
<!-- etc. -->
```

### Les interactions ne fonctionnent pas
Vérifiez que les scripts sont chargés dans le bon ordre :
```html
<script src="/static/js/apple-interactions.js"></script>
<!-- Puis les autres modules -->
```

### Le dark mode ne fonctionne pas
Assurez-vous que dark-mode.css est chargé et que l'attribut `data-theme` est défini sur `<html>`.

## 📞 Support

Pour toute question ou problème, consultez :
- `public/demo.html` - Démonstration complète
- Commentaires dans le code source
- Issues GitHub du projet

---

**Version:** 1.0  
**Dernière mise à jour:** Janvier 2026  
**Auteur:** GitHub Copilot Agent

🎉 **Bonne utilisation de votre interface Apple-grade !**
