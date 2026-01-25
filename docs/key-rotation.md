# Rotation Ed25519 — clé active + keyring (KID)

## Objectif

Permettre une **rotation de clé Ed25519** sans casser la vérification des **receipts** déjà émis :
- **1 clé active** (seed) pour signer les nouveaux receipts/tokens.
- **Un keyring de vérification** (clés publiques historiques) indexé par **`kid`** pour vérifier les receipts anciens.

Cette étape est **rétro-compatible** : si la config ne contient que `ed25519_seed_b64` + `ed25519_kid`, le serveur fonctionne comme avant.

## Concepts

- **Clé active (signing)**  
  - `security.ed25519_seed_b64` (32 bytes base64 standard)  
  - `security.ed25519_kid` (identifiant stable)
- **Keyring de vérification (historique, public)**  
  - `security.ed25519_verify_keys[]` (liste de `(kid, public_key_b64)`)

Le serveur construit un dictionnaire `kid -> VerifyingKey` contenant :
- la **clé active** (dérivée du seed) sous `ed25519_kid`
- toutes les clés publiques historiques listées dans `ed25519_verify_keys`

## Format config (TOML)

Dans `config/config.toml` :

```toml
[security]
ed25519_kid = "k2026_01"
ed25519_seed_b64 = "...."

# Clés publiques historiques (optionnel)
[[security.ed25519_verify_keys]]
kid = "k2025_12"
public_key_b64 = "...."
```

Règles :
- `ed25519_verify_keys` peut être vide.
- Un `kid` **ne doit pas apparaître deux fois** (sinon le serveur refuse de démarrer).

## Procédure de rotation (safe)

### A — Inspecter / archiver la situation actuelle
```bash
qcm_server admin keys show-public
```
Conserver la sortie (kid + clés publiques).

### B — Générer une proposition de rotation
```bash
qcm_server admin keys rotate-ed25519
# ou
qcm_server admin keys rotate-ed25519 --out /path/rotation.toml
```

> Cette commande **ne modifie pas la config**. Elle produit un **snippet TOML** à copier/coller.

### C — Appliquer la rotation dans `config.toml`
1) Remplacer `ed25519_kid` + `ed25519_seed_b64` par les **nouvelles** valeurs.  
2) Ajouter l’**ancienne** clé active dans `[[security.ed25519_verify_keys]]` (la commande l’inclut automatiquement).  
3) Conserver les clés historiques existantes.

### D — Redémarrer le serveur
Après redémarrage :
- les nouveaux receipts sont signés avec la nouvelle clé active
- les anciens receipts restent vérifiables via leur `kid` dans le keyring

## Vérification des receipts (compat examens)

Le serveur vérifie un receipt en utilisant **la clé correspondant au `kid` stocké avec le receipt**.
- Si `kid` inconnu : la vérification échoue avec `reason = "unknown_kid"` (pas de fallback silencieux).

## Rollback

Pour revenir en arrière :
- restaurer l’ancien `ed25519_kid` + `ed25519_seed_b64` en clé active
- conserver (ou compléter) le keyring de vérification

## Séparation des environnements

Ne **jamais** réutiliser un seed **prod** en dev/staging (compromission = révoquer la clé + rotation immédiate).
