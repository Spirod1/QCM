# Politique de sauvegarde (backup-policy)

**Objectif CDC :** double sauvegarde + restauration contrôlée (durabilité, auditabilité).

## Ce qui doit être sauvegardé
- Base SQLite (`db/qcm.sqlite`) + fichiers associés (WAL/SHM si présents).
- Dossier `data/` (packs, assets, exports).
- Config (`config/`) + secrets (hors repo, via coffre à secrets).
- Journal d’audit append-only (si séparé).

## Stratégie “double backup”
1) **Backup primaire** : snapshots fréquents sur disque local (ex. toutes les 5 min pendant examen, puis 30 min hors examen).
2) **Backup secondaire** : copie indépendante (hôte distant, stockage objet, ou support séparé) au moins toutes les 30–60 min.

## Intégrité & chiffrement
- Chaque archive doit inclure :
  - hash SHA-256 (fichier `.sha256`),
  - métadonnées (date, version, `request_id` du déclenchement).
- Chiffrement au repos (ex. age/sops/gpg) pour tout backup hors machine.
- Rotation des clés : documentée + testée (voir `docs/key-rotation.md` si présent).

## Rétention (recommandée)
- 24h : conserver chaque snapshot (granularité 5–10 min)
- 7j : conserver 1 snapshot / heure
- 365j : conserver 1 snapshot / jour (aligné RGPD/ops)

## Procédure de backup (exemple)
- Geler les écritures applicatives si possible (hors fenêtre d’examen : maintenance).
- Copier le fichier DB + WAL/SHM en cohérence (ou utiliser `sqlite3 .backup`).
- Compresser + chiffrer.
- Calculer `sha256`.
- Répliquer sur le secondaire.
