# Accessibilité (A11y) — baseline (CDC Step23)

Objectif: améliorer l’usage clavier et la lisibilité des états critiques sans introduire de framework.

## Clavier + focus

- Les actions principales utilisent des `<button>` (activation clavier native).
- Ajout d’un style `:focus-visible` pour rendre le focus toujours visible.
- Les overlays bloquants (offline/lockdown) prennent le focus (best effort).

## Skip link

- Ajout d’un lien « Aller au contenu » en tout début de page :
  - `<a class="skip-link" href="#main">Aller au contenu</a>`
- Le conteneur principal porte `id="main"`.

## Dialogs / overlays

- Overlay bloquant: `role="dialog"` + `aria-modal="true"` (déjà présent).
- Focus best effort sur le bouton (si présent) ou sur la carte dialog.

## Annonces d’état (screen readers)

- Ajout de 2 zones `aria-live` :
  - `aria-live="polite"` pour les avertissements non bloquants
  - `aria-live="assertive"` pour les erreurs/états bloquants (ex: lockdown / navigateur incompatible)

## Limitations connues (sans tests)

- Pas de focus-trap complet (best effort uniquement).
- Pas de tests automatiques A11y à cette étape.
