# CHANGELOG — Step23 (Compat navigateurs + A11y + fallback multi-tab)

## Résumé

- Compat navigateurs « exécutable » :
  - détection runtime des APIs critiques via `detectClientCapabilities()`
  - écran bloquant si minimum global absent
  - écran bloquant spécifique EXAM si APIs strictes manquantes (fail-closed)
- Fallback multi-tab en EXAM :
  - si `BroadcastChannel` absent, utilisation de `localStorage` + événement `storage`
  - détection et verrouillage immédiat (purge + overlay) en cas de multi-onglet
- Accessibilité :
  - `:focus-visible`, `skip-link`, zones `aria-live`, focus best effort sur overlay.

**EXAM** : sécurité inchangée (pas de fuite de réponses).  
**Serveur** : inchangé.

## Fichiers modifiés

- `public/index.html`
- `public/static/app.js`
- `public/static/app.css`
- `docs/browser-compat.md`
- `docs/accessibility.md` (nouveau)
- `docs/CHANGELOG_step23.md` (ce fichier)
