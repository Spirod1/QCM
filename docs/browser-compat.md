# Compat navigateurs & politique de dégradation (Step16)

Objectif: documenter les APIs Web critiques et la stratégie « best effort / fail-closed »,
sans implémenter de fallback lourd à cette étape.

## Baseline recommandée (EXAM)

Baseline prudente (à valider en recette):
- Chrome / Edge (Chromium): versions « evergreen »
- Firefox: ESR ou récent
- Safari: récent (macOS + iOS)

> En EXAM, la politique par défaut est **fail-closed** si une API crypto/anti-triche critique manque.

## APIs critiques

### Tableau de compat (qualitatif)

| API | Usage plateforme | Criticité EXAM | Dégradation / fallback (doc) |
|---|---|---:|---|
| WebCrypto / SubtleCrypto | déchiffrement packs + HMAC heartbeat/autosave + signatures | **Bloquant** | **EXAM: bloquer** (message explicite). TRAINING: selon mode, possible lecture seule si déjà prévu. |
| BroadcastChannel | UX multi-onglet (coordination) | Moyen (enforcement serveur via writer-token) | Si absent en EXAM: fallback **localStorage + storage event** (fail-closed si localStorage indisponible). |
| Page Visibility API | détection d’arrière-plan + signaux anti-triche | Moyen | Si absent: se reposer sur `focus/blur` (plus bruité). |
| Service Worker | préchargement / cache contrôlé | Moyen | Si absent: fonctionner « online only », pas de cache SW. |
| Cache API | stockage du pack chiffré / assets | Moyen | Si absent: fallback mémoire + re-fetch réseau; ne jamais stocker du clair. |
| IndexedDB | stockage structuré (si utilisé) | Faible/Moyen | Si absent: fallback `localStorage` pour **données non sensibles** uniquement; EXAM reste sécurisé via verrouillage. |
| Fullscreen API | ergonomie + réduction distractions | Faible/Moyen | Si absent/refusé: continuer (ou sanction UX) selon politique. |

## Politique de dégradation

- **EXAM**
  - WebCrypto manquant ⇒ **bloquer** (fail-closed), car impossibilité de respecter « aucune bonne réponse déductible côté client » + chiffrement/déverrouillage.
  - APIs non-crypto (BroadcastChannel/Visibility/Fullscreen/Cache/SW) ⇒ **best effort**:
    - continuer l’examen si possible,
    - appliquer writer-token côté serveur (anti multi-tab),
    - appliquer watchdog/lockdown côté client si liveness perdue.

- **TRAINING**
  - Best effort plus permissif: si une API manque, privilégier une UX dégradée plutôt que bloquer,
    tant que la sécurité EXAM n’est pas impactée.

## Points à valider (Step perf / recette)

- Versions minimales exactes (par API) pour Safari (iOS) et Firefox ESR.
- Comportement avec WebViews (iOS in-app browsers) et mode « private browsing » (Cache/IDB).



## Runtime gating (CDC Step23)

La plateforme fait une détection runtime des capacités du navigateur et applique une politique **fail-closed** quand une API critique manque.

### Minimum global (application)

Bloquant si absent :
- `fetch`
- `crypto.subtle` (WebCrypto / SubtleCrypto)
- `TextEncoder`

Comportement : écran « Navigateur non supporté » + liste des APIs manquantes.

### EXAM strict (anti-triche + stockage pack)

Bloquant si absent :
- Minimum global
- Page Visibility API (`document.visibilityState`)
- `localStorage` (fallback multi-onglet)
- CacheStorage / Cache API (`caches.open`) pour le pack EXAM

Comportement : écran « Navigateur incompatible avec le mode examen ».

### TRAINING

Politique plus permissive :
- `IndexedDB` est requis pour le SRS local-first ; si absent, l'UI SRS est désactivée et l'entraînement classique reste disponible si possible.
