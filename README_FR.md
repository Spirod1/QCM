# QCM Platform v1 (Windows 10/11)

Plateforme **QCM / EXAM** + **Training**.

- Front: **HTML/CSS/JS vanilla** (aucun framework).
- Back: **Rust (axum/tokio/tower)** = source de vérité (auth, autorisations, chrono officiel, scoring, scellage, anti-rejeu, analytics, audit, persistance).
- DB: **SQLite WAL** + migrations.
- Mode **EXAMEN**: **les réponses correctes ne sont jamais envoyées au client**, et ne sont jamais dérivables via un secret côté client.
- Mode **TRAINING**: feedback immédiat + explications + decks perso **local-first** (IndexedDB), import/export JSON v1.

> Note importante (environnement de génération) : le dépôt est complet, mais **la compilation Rust n’est pas possible dans l’environnement d’export**. Sur Windows, construisez `qcm_server.exe` (commande indiquée ci-dessous), puis lancez les scripts .bat.

---

## Arborescence livrée

```
QCM_Platform_v1/
  bin/                 # qcm_server.exe (à compiler sous Windows si absent)
  config/config.toml
  certs/               # TLS optionnel (gen_cert.bat (ou gen_cert.ps1))
  db/migrations/
  data/
    training/public_decks/
    training/deck_schema_v1.json
    examples/          # drafts & exemples JSON
  public/              # front vanilla
  scripts/
    build.bat init.bat run.bat stop.bat gen_cert.bat
    init.ps1 run.ps1 stop.ps1 gen_cert.bat (ou gen_cert.ps1)  # (optionnel)
    tests/
  src/ Cargo.toml      # code serveur Rust
  README_FR.md
  LICENSE
```

---

## Prérequis Windows

- Windows 10/11
- PowerShell 5+ (ou PowerShell 7)
- (Si `bin/qcm_server.exe` absent) Rust toolchain:
  - installer Rust via rustup (MSVC recommandé)
  - puis `cargo build --release`

---

## Build (si nécessaire)

Dans `QCM_Platform_v1/` :

```powershell
# build release
cargo build --release

# copier l'exe dans /bin
Copy-Item .\target\release\qcm_server.exe .\bin\qcm_server.exe -Force
```

---

## Démarrage rapide

### 1) Initialiser DB + secrets (sans comptes par défaut)

```bat
cd /d C:\QCM_Platform_v1
scripts\init.bat
```

Par défaut, `init.bat` (ou `init.ps1`) :
- génère `root_secret_b64` + `ed25519_seed_b64` (32 bytes base64) et les injecte dans `config/config.toml`
- crée la DB SQLite (migrations)
- **NE crée PAS de comptes par défaut**

> **Premier lancement** : Au démarrage du serveur, si aucun utilisateur n'existe, l'interface web vous demandera de créer le compte administrateur directement depuis le navigateur.

> **Mode développement** : Pour créer des comptes de test avec exemples, utilisez : `scripts\init.ps1 -AdminUser admin -AdminPass admin123! -GraderUser grader -GraderPass grader123! -StudentUser student -StudentPass student123! -WithExamples`

### 2) Lancer le serveur

```bat
scripts\run.bat
```

Serveur par défaut: `http://127.0.0.1:8080/`

### 3) Ouvrir le client

Ouvrez :
- `http://127.0.0.1:8080/`

---

## Problèmes courants (Windows)

### Erreur : "serve n'est pas reconnu en tant que commande..."

```
'serve' n'est pas reconnu en tant que commande interne ou externe,
un programme exécutable ou un fichier de commandes.
```

**Cause** : `serve`, `init`, `admin` ne sont pas des commandes Windows autonomes, ce sont des sous-commandes de `qcm_server.exe`.

**Solution** : Utilisez la syntaxe complète avec l'exécutable :

```bat
bin\qcm_server.exe serve      # au lieu de : serve
bin\qcm_server.exe init       # au lieu de : init
bin\qcm_server.exe admin      # au lieu de : admin
```

**Recommandation** : Utilisez les scripts fournis (`start.bat`, `run.bat`, `init.bat`) qui gèrent automatiquement la syntaxe correcte.

### Erreur : "Le chemin d'accès spécifié est introuvable"

```
C:\...\QCM\bin>qcm_server.exe serve
Error: read config: config/config.toml
Caused by:
    Le chemin d'accès spécifié est introuvable. (os error 3)
```

**Cause** : `qcm_server.exe` cherche les fichiers de configuration (comme `config/config.toml`) par rapport au **répertoire courant**, pas par rapport à l'emplacement de l'exécutable.

**Solution** : Lancez toujours `qcm_server.exe` depuis le **dossier racine** du projet :

```bat
# ✓ CORRECT - depuis la racine
C:\QCM>bin\qcm_server.exe serve

# ❌ INCORRECT - depuis bin/
C:\QCM\bin>qcm_server.exe serve
```

**Recommandation** : Utilisez `start.bat` depuis le dossier racine - il se place automatiquement dans le bon répertoire.

### Erreur : "MFA_ENC_KEY is required"

```
C:\...\QCM>bin\qcm_server.exe serve
Error: MFA_ENC_KEY is required (32 bytes base64)
```

**Cause** : La variable d'environnement `MFA_ENC_KEY` n'est pas définie. Cette clé est requise pour le chiffrement des données MFA (authentification multi-facteurs).

**Solution rapide** : Utilisez `start.bat` ou `run.bat` qui génèrent automatiquement cette clé :

```bat
C:\QCM>start.bat
```

**Solution manuelle** : Si vous devez lancer manuellement, générez et définissez la variable avant de lancer le serveur :

```powershell
# PowerShell - génération simple et sécurisée
$rng = [System.Security.Cryptography.RNGCryptoServiceProvider]::new()
$bytes = New-Object byte[] 32
$rng.GetBytes($bytes)
$rng.Dispose()
$env:MFA_ENC_KEY = [Convert]::ToBase64String($bytes)
bin\qcm_server.exe serve
```

Ou utilisez les scripts fournis :
- `scripts\run.bat` : génère MFA_ENC_KEY et lance le serveur en arrière-plan
- `start.bat` : génère MFA_ENC_KEY et lance le serveur au premier plan (plus simple)

### Script start.bat - Méthode recommandée

Pour éviter tous ces problèmes, utilisez le script `start.bat` situé à la racine du projet :

```bat
C:\QCM>start.bat
```

Ce script :
- ✓ Se place automatiquement dans le bon répertoire
- ✓ Génère `MFA_ENC_KEY` automatiquement si non définie
- ✓ Initialise la base de données si elle n'existe pas encore
- ✓ Lance le serveur avec la configuration correcte
- ✓ Affiche l'URL de connexion

**Premier lancement - Création du compte administrateur :**

Au premier lancement, aucun compte par défaut n'est créé pour des raisons de sécurité.

1. Ouvrez votre navigateur à l'adresse `http://127.0.0.1:8080` (ou `https://127.0.0.1:8443` si TLS activé)
2. L'interface affichera automatiquement un formulaire "Bienvenue ! 🎓"
3. Créez votre compte administrateur en fournissant :
   - **Email** : votre adresse email
   - **Mot de passe** : un mot de passe fort (min. 8 caractères)
4. Une fois créé, vous serez automatiquement connecté en tant qu'administrateur

> ⚠️ **Important** : Choisissez un mot de passe fort dès le premier lancement. Ce compte administrateur a tous les privilèges sur la plateforme.

**Mode développement avec comptes de test :**

Pour créer des comptes de test avec des exemples d'examens :
```powershell
.\scripts\init.ps1 -AdminUser admin -AdminPass admin123! -GraderUser grader -GraderPass grader123! -StudentUser student -StudentPass student123! -WithExamples
```

### Fichier bin/LISEZMOI.txt

Pour plus d'informations sur l'utilisation de `qcm_server.exe`, consultez le fichier `bin/LISEZMOI.txt` qui explique en détail la syntaxe correcte et les erreurs courantes.

---

## TLS (optionnel v1)

### Générer un cert auto-signé

```bat
scripts\gen_cert.bat
```

Puis éditez `config/config.toml` :

```toml
[tls]
enable = true
cert_path = "certs/server.crt.pem"
key_path = "certs/server.key.pem"
```

Relancez `run.ps1`.

> En prod : utilisez un certificat valide. En local, l’auto-signé suffit.

---

## Concepts clés sécurité (EXAM)

### Aucune réponse correcte côté client

- Le **pack EXAM** téléchargé en PREOPEN contient :
  - manifest non sensible (ids, tags, type, ordre, tailles)
  - blocs **chiffrés AES-GCM**, 1 bloc = 1 question (stem + choices + tags + weight)
- **Aucune clé de déchiffrement complète** n’est persistée côté client :
  - déverrouillage par fenêtres (window N) via `/unlock_window`
  - le serveur délivre un **unlock token** court TTL
  - si la connectivité est perdue : le client purge l’UI + caches + clés en mémoire

### Anti-rejeu + séquençage

- Tous les endpoints sensibles `heartbeat / unlock_window / autosave / seal / event` utilisent un `seq` monotone.
- Le serveur rejette `seq <= last_client_seq`.

### Chrono officiel = serveur

- `READY` démarre le chrono officiel (`started_at_ms`) côté serveur.
- Le client affiche un temps local **calé** sur `server_now_ms`.

### Seal durable

- `POST /seal` :
  - vérifie l’ACK serveur `last_server_ack_seq` vs `client_last_ack_seq`
  - commit DB durable (SQLite WAL)
  - calcule score serveur
  - retourne un **receipt signé** (ed25519)

---

## Workflow EXAMEN

### Admin : créer + publier un examen

#### Option A : UI minimal (recommandé en démo)
- Connectez-vous en Admin via la page d’accueil
- “Sauver draft” puis “Publier”
- Notez `exam_version_id`

#### Option B : curl / PowerShell

Créer un draft :
```powershell
# Connexion unifiée (auto-détection du rôle)
$token = (Invoke-RestMethod -Method Post http://127.0.0.1:8080/login -ContentType "application/json" -Body (@{identifier="admin@example.com";password="VotreMotDePasse"}|ConvertTo-Json)).session_token
$h = @{ Authorization="Bearer $token" }

$draft = Get-Content .\data\examples\exam_example_draft.json -Raw | ConvertFrom-Json
Invoke-RestMethod -Method Post http://127.0.0.1:8080/admin/qcm -Headers $h -ContentType "application/json" -Body (@{exam_id=$null;draft=$draft}|ConvertTo-Json -Depth 20)
```

Publier :
```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:8080/admin/qcm/exam_example_v1/publish -Headers $h -ContentType "application/json" -Body "{}"
```

### Admin : gate

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:8080/admin/exam/<exam_version_id>/arm   -Headers $h -ContentType "application/json" -Body "{}"
Invoke-RestMethod -Method Post http://127.0.0.1:8080/admin/exam/<exam_version_id>/start -Headers $h -ContentType "application/json" -Body "{}"
Invoke-RestMethod -Method Post http://127.0.0.1:8080/admin/exam/<exam_version_id>/close -Headers $h -ContentType "application/json" -Body "{}"
```

### Étudiant : passer un examen (UI)

- Login étudiant
- “Pré-télécharger (PREOPEN)”
- “Démarrer (READY)”
- Répondre → autosave
- “Sceller maintenant” → receipt signé

Offline :
- si la connexion est perdue, l’UI se purge et bloque (conformément au CDC)

---

## Workflow TRAINING

- “Training” → decks publics
- Feedback immédiat
- “Refaire uniquement erreurs”
- Deck perso :
  - Import JSON deck v1 → IndexedDB (namespace par `user_storage_ns` si authentifié, sinon `local_only`)
  - Export : exporter **un deck** (v1)

Schéma JSON v1 :
- `data/training/deck_schema_v1.json`

---

## Correcteur (grader)

UI minimal “Correcteur” :
- Résultats : `/grader/exam/{id}/results`
- Analytics : `/grader/exam/{id}/analytics` (distractors + timing p50/p95/p99)
- Regrade : `/grader/exam/{id}/regrade` (audit trail + regrade_runs)

---

## Cohorts et provisioning

- **Créer un cohort**: `POST /admin/cohorts` avec `{name: "..."}`
- **Lister cohorts**: `GET /admin/cohorts`
- **Membres du cohort**: `GET /admin/cohorts/:cohort_id/members`
- **Import CSV membres**: `POST /admin/cohorts/:cohort_id/import_csv`
  - Format: `username` (première colonne)
  - Modes: `create_only` ou `upsert`
  - Génère des mots de passe temporaires pour nouveaux comptes
- **Désactiver utilisateur**: `POST /admin/users/:user_id/disable` avec `{disabled: true|false}`
  - Kick immédiat des sessions actives

---

## Accommodations (CDC §28)

Le système d'accommodations permet de définir des aménagements pour les utilisateurs (étudiants avec besoins spéciaux).

### Configuration par utilisateur

- **Définir accommodations**: `PUT /admin/users/:user_id/accommodations`
- **Consulter accommodations**: `GET /admin/users/:user_id/accommodations`

### Paramètres disponibles

```json
{
  "time_multiplier_x100": 150,  // 150 = 1.5x temps (tiers-temps)
  "extra_time_ms": 0,            // Temps supplémentaire fixe (ms)
  "large_font": false,           // Police agrandie
  "high_contrast": true,         // Contraste élevé
  "screen_reader_optimized": false,
  "notes": "Dyslexie diagnostiquée"
}
```

### Validation
- `time_multiplier_x100`: entre 50 (0.5x) et 400 (4.0x)
- `extra_time_ms`: entre 0 et 7200000 (2 heures max)
- `notes`: max 1000 caractères

---

## Randomisation intelligente (CDC §8)

Le système de randomisation avancée évite le clustering de questions similaires :

### Configuration (`config/config.toml`)

```toml
[exam]
randomize_questions_default = true
max_run_per_tag = 2
intelligent_spacing = true  # Active la randomisation intelligente
min_tag_spacing = 3         # Espace minimum entre questions de même tag
```

### Algorithme
1. Extraction des tags de chaque question
2. Bucketing par tag principal (premier tag)
3. Shuffle déterministe par bucket (basé sur seed)
4. Application d'un espacement minimum (anti-répétition)
5. Output déterministe basé sur `attempt_seed`

### Avantages
- Évite les séquences de questions du même thème
- Meilleure distribution de la difficulté
- Déterminisme total (même ordre pour même seed)
- Compatible avec tous les modes de shuffle existants

---

## Détection mobile et blocage (CDC §28)

Le mode EXAM bloque automatiquement les appareils mobiles et petits écrans :

### Critères de détection
- User-Agent (Android, iPhone, iPad, etc.)
- Largeur d'écran < 768px

### Comportement
- **Mode EXAM**: blocage total avec message explicatif
- **Mode TRAINING**: pas de blocage (compatible mobile)

### Message affiché
```
Appareil non supporté

Les examens doivent être passés sur un ordinateur 
avec un écran d'au moins 768px de large.

Votre appareil : largeur d'écran = 375px

[Réessayer] [Retour]
```

---

## CI Fuzzing (CDC §39)

Le fuzzing continu est intégré via GitHub Actions :

### Workflow `.github/workflows/fuzz.yml`
- Exécution quotidienne (3h du matin UTC)
- Déclenchement manuel possible
- Time-boxed à 5 minutes
- Archive les crashs (rétention 30 jours)
- Notification en cas d'échec

### Targets de fuzzing
- `expk_extract` : validation du déchiffrement de packs
- Autres targets possibles : JSON import, CSV parsing

### Commande locale

```bash
cd tools/fuzz
cargo +nightly fuzz run expk_extract -- -max_total_time=300
```

---

## Tests

### 1) Sécurité headers (CSP, etc.)

```powershell
.\scripts\tests\check_headers.ps1 -BaseUrl "http://127.0.0.1:8080"
```

### 2) Absence de fuites (payloads JSON EXAM)

```powershell
.\scripts\tests\no_answers_leak.ps1 -BaseUrl "http://127.0.0.1:8080"
```

### 3) Offline lock côté serveur (unlock refusé sans heartbeat)

```powershell
.\scripts\tests\offline_lockdown_server.ps1 -BaseUrl "http://127.0.0.1:8080"
```

### 4) Charge (k6)

Installer k6, puis :

```powershell
.\scripts\tests\run_k6.ps1 -Script "load_burst_k6.js" -BaseUrl "http://127.0.0.1:8080" -Vus 200
.\scripts\tests\run_k6.ps1 -Script "load_soak_k6.js"  -BaseUrl "http://127.0.0.1:8080" -Vus 50 -Duration "2m"
```

---

## Notes perf v1

- SQLite WAL + busy_timeout
- Packs EXAM chargés depuis la DB puis chiffrés, et peuvent être mis en cache mémoire (v1 simple)
- Objectif 1000 connexions : prévoir un mini-PC récent, et ajuster la config (timeouts, journal WAL, etc.)

---

## Sécurité / limites connues v1

- MFA/TOTP admin/grader : cadré mais non implémenté (optionnel v2).
- Vérification signature `unlock_token` côté client : cadrée (clé publique exposée), mais la v1 UI se concentre sur le flux fonctionnel.
- Tests “offline purge” automatisés côté navigateur : scriptable via Playwright, mais fourni en manuel/observabilité (UI purge automatique).

---

## Support / Dév

- code serveur : `src/`
- logs : `RUST_LOG=info`
- endpoints principaux : voir `src/exam.rs`, `src/admin.rs`, `src/grader.rs`, `src/auth.rs`

## Attempt lifecycle (EXAMEN)

États serveur (DB `attempts.state`) : **PREOPEN → ACTIVE → (LOCKDOWN) → SEALED**.  
`AUTO_SEALED` est un scellage serveur (ex. expiration) et est traité comme `SEALED` côté API.

### Invariants (routes)

- `POST /exam/:exam_version_id/preopen`
  - Crée/récupère une tentative **uniquement** si l’examen est `ARMED` ou `RUNNING`.
  - Invariant DB : une seule tentative non scellée par `(exam_version_id, user_id)`.

- `POST /exam/:exam_version_id/ready`
  - Transition autorisée : **PREOPEN → ACTIVE**.
  - **Idempotent** si déjà `ACTIVE` : renvoie l’état actuel (et peut réémettre un `writer_token`), sans réinitialiser `started_at_ms`.

- `POST /exam/:exam_version_id/unlock_window`
  - Autorisé **uniquement** en `ACTIVE`.
  - Autorisé en `LOCKDOWN` **seulement** si `incident_mode=true` (sinon refus).
  - Déverrouillage progressif par **fenêtre N** : `want_window_index <= floor(max_progress/window_size)+1`.
  - Requête signée **HMAC-SHA256** (secret RAM-only côté client) + `client_seq` monotone anti-rejeu.

- `POST /exam/:exam_version_id/autosave`, `POST /exam/:exam_version_id/heartbeat`, `POST /exam/:exam_version_id/event`
  - Autorisés **uniquement** en `ACTIVE` ou `LOCKDOWN`.
  - Jamais en `SEALED` / `AUTO_SEALED`.

- `POST /exam/:exam_version_id/seal`
  - Transition autorisée : **ACTIVE/LOCKDOWN → SEALED**.
  - Si déjà scellée, la route est **idempotente** et renvoie le reçu existant (`attempt_seal_receipts`).

### Test non-régression (PowerShell)

Exécuter, serveur démarré :

```powershell
pwsh -File scripts/tests/attempt_state_machine.ps1
pwsh -File scripts/tests/heartbeat_hmac_seq.ps1
pwsh -File scripts/tests/unlock_window_strict.ps1
```


## Scellage (CDC) et reçu signé

- Route: `POST /exam/{exam_version_id}/seal`
- Réponse: `receipt_json` + `receipt_sig_b64` + `kid` (Ed25519), et éventuellement `score_milli` si autorisé.

Vérification offline (sans dépendances lourdes) :

```powershell
pwsh -File scripts/tests/seal_receipt.ps1 -BaseUrl "http://127.0.0.1:8080"
```

Le script utilise `cargo run --bin verify_receipt` pour vérifier la signature Ed25519 à partir de la clé publique fournie par `/public/keys`.


## Tests anti-triche (événements)

```powershell
pwsh -File scripts/tests/anti_cheat_events.ps1 -BaseUrl "http://127.0.0.1:8080"
```


## Persistance CDC (seal/autosave)

- `seal`: réponse envoyée uniquement après commit durable (WAL + synchronous=FULL + transaction IMMEDIATE).
- `autosave`: synchronous=NORMAL par défaut, mais le serveur force synchronous=FULL au moins une fois par `cfg.exam.autosave_max_risk_ms`.

### Scripts

- Test durabilité seal: `pwsh -File scripts/tests/seal_durable.ps1 -BaseUrl http://127.0.0.1:8080`
- Load k6 mix (ready+heartbeat+unlock+autosave): `pwsh -File scripts/tests/run_k6.ps1 -Script load_exam_mix_k6.js -BaseUrl http://127.0.0.1:8080`


## Security & Perf validation (verrouillage produit)

### Headers sécurité (CSP, HSTS)
- Middleware `security_headers` active une CSP stricte (pas d'inline) :
  - `default-src 'self'`
  - `script-src 'self'`
  - `object-src 'none'`
  - `base-uri 'none'`
  - `frame-ancestors 'none'`
- HSTS est ajouté **uniquement** si `tls` est activé dans `config.toml`.

### Rate limiting
- `/login` : token-bucket en mémoire, limité par IP et par couple (IP,username).
- Routes EXAMEN sensibles :
  - `/event` : anti-spam (burst toléré, limitation soutenue par attempt).
  - `/autosave` : anti-spam (≤1Hz attendu, burst toléré).

### Tests adversariaux
- Aucun leak de réponses/corrections (JSON endpoints) :
  - `pwsh -File scripts/tests/no_answers_leak.ps1 -BaseUrl http://127.0.0.1:8080`
- Rejeu / out-of-order (anti-rejeu HMAC+seq) :
  - Heartbeat : `pwsh -File scripts/tests/heartbeat_hmac_seq.ps1 -BaseUrl http://127.0.0.1:8080`
  - Unlock : `pwsh -File scripts/tests/unlock_window_strict.ps1 -BaseUrl http://127.0.0.1:8080`
  - Event : `pwsh -File scripts/tests/replay_event.ps1 -BaseUrl http://127.0.0.1:8080`
- Offline purge (manuel) :
  1) Démarrer un examen, déchiffrer 1–2 questions.
  2) Couper le réseau (ou devtools offline).
  3) Vérifier : DOM questions vidé + overlay bloquant + clés/buffers purgés.
  4) Revenir en ligne : le client redemande un `unlock_window` et réhydrate.

### Budgets perf (k6)
> Important: utiliser des **comptes étudiants distincts** (une session + une tentative active par compte).
- Burst "1000 starts" (login+preopen+ready+1 heartbeat) :
  - `USERS_CSV="u1:p1,u2:p2,..."`
  - `pwsh -File scripts/tests/run_k6.ps1 -Script load_burst_k6.js -Vus 1000 -BaseUrl http://127.0.0.1:8080`
- Steady-state "1000 heartbeats" :
  - `pwsh -File scripts/tests/run_k6.ps1 -Script load_soak_k6.js -Vus 1000 -Duration 2m -BaseUrl http://127.0.0.1:8080`
- Sortie: `scripts/tests/report.txt` (p95/p99 sur `http_req_duration` et sous-métriques taguées).

### Build release (LTO + panic abort)
- Profil `release` : `panic=abort`, `lto=true`, `codegen-units=1`, `opt-level=3`
- Commande recommandée:
  - Windows PowerShell:
    - `$env:RUSTFLAGS="-C lto -C codegen-units=1 -C opt-level=3"; cargo build --release`
