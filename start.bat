@echo off
setlocal
REM =============================================================================
REM start.bat - Script de démarrage simple pour QCM Server (Windows)
REM =============================================================================
REM Ce script doit être lancé depuis le dossier racine du projet.
REM Il initialise automatiquement la base de données et génère les clés
REM nécessaires avant de démarrer le serveur.
REM =============================================================================

REM Se placer dans le dossier du script (racine du projet)
cd /d "%~dp0"

echo ========================================
echo  QCM Server - Demarrage automatique
echo ========================================
echo.

REM Vérifier si le binaire existe
if not exist "bin\qcm_server.exe" (
  echo [ERREUR] bin\qcm_server.exe introuvable !
  echo.
  echo Vous devez compiler le projet d'abord :
  echo   cargo build --release
  echo   copy target\release\qcm_server.exe bin\
  echo.
  pause
  exit /b 1
)

REM Vérifier si la DB existe, sinon initialiser
if not exist "db\qcm.sqlite" (
  echo [INFO] Base de donnees absente. Initialisation...
  call scripts\init.bat
  if errorlevel 1 (
    echo [ERREUR] L'initialisation a echoue.
    pause
    exit /b 1
  )
  echo.
)

REM Générer MFA_ENC_KEY si non définie
if not defined MFA_ENC_KEY (
  echo [INFO] Generation de MFA_ENC_KEY...
  for /f "delims=" %%k in ('powershell -NoProfile -Command "$rng = [System.Security.Cryptography.RNGCryptoServiceProvider]::new(); $bytes = New-Object byte[] 32; $rng.GetBytes($bytes); $rng.Dispose(); [Convert]::ToBase64String($bytes)"') do set MFA_ENC_KEY=%%k
  if not defined MFA_ENC_KEY (
    echo [ERREUR] Impossible de generer MFA_ENC_KEY.
    pause
    exit /b 1
  )
  echo [OK] MFA_ENC_KEY generee.
)

echo.
echo ========================================
echo  Lancement du serveur...
echo ========================================
echo.

REM Lancer le serveur
set MFA_ENC_KEY=%MFA_ENC_KEY%
bin\qcm_server.exe --config config\config.toml serve

if errorlevel 1 (
  echo.
  echo [ERREUR] Le serveur s'est arrete avec une erreur.
  pause
  exit /b 1
)

echo.
echo ========================================
echo  INFORMATIONS DE CONNEXION
echo ========================================
echo.
echo URL du serveur : http://127.0.0.1:8080
echo.
echo Comptes par defaut :
echo   - Administrateur : admin / admin123!
echo   - Correcteur     : grader / grader123!
echo   - Etudiant       : student / student123!
echo.
echo IMPORTANT : Changez ces mots de passe en production !
echo.
echo Pour arreter le serveur, appuyez sur Ctrl+C
echo ou utilisez scripts\stop.bat dans une autre console.
echo ========================================
echo.
pause
