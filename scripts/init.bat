@echo off
setlocal EnableDelayedExpansion
cd /d "%~dp0.."

if not exist "bin\qcm_server.exe" (
  echo [INFO] Binaire absent. Build en cours...
  call "%~dp0build.bat"
  if errorlevel 1 exit /b 1
)

REM --- Créer les répertoires nécessaires ---
if not exist "db" mkdir db
if not exist "data" mkdir data
if not exist "data\training" mkdir data\training
if not exist "data\training\public_decks" mkdir data\training\public_decks

REM --- Génération secrets si placeholders dans config\config.toml ---
echo [INFO] Verification des secrets...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0generate_secrets.ps1"

REM --- Génération MFA_ENC_KEY si non définie ---
if not defined MFA_ENC_KEY (
  echo [INFO] Generation MFA_ENC_KEY...
  for /f "delims=" %%k in ('powershell -NoProfile -Command "$rng = [System.Security.Cryptography.RNGCryptoServiceProvider]::new(); $bytes = New-Object byte[] 32; $rng.GetBytes($bytes); $rng.Dispose(); [Convert]::ToBase64String($bytes)"') do set MFA_ENC_KEY=%%k
)

echo [INFO] Init DB (sans comptes par defaut - utilisez l'interface web pour creer le premier admin)
bin\qcm_server.exe --config config\config.toml init
if errorlevel 1 (
  echo [ERREUR] Init a echoue.
  exit /b 1
)

echo [OK] Init termine.
echo.
echo IMPORTANT: Au premier lancement, utilisez l'interface web pour creer le compte administrateur.
echo.
exit /b 0
