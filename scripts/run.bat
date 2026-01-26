@echo off
setlocal
cd /d "%~dp0.."

if not exist "bin\qcm_server.exe" (
  echo [INFO] Binaire absent. Build en cours...
  call "%~dp0build.bat"
  if errorlevel 1 exit /b 1
)

if not exist "db\qcm.sqlite" (
  echo [INFO] DB absente. Init en cours...
  call "%~dp0init.bat"
  if errorlevel 1 exit /b 1
)

REM --- Génération MFA_ENC_KEY si non définie ---
if not defined MFA_ENC_KEY (
  echo [INFO] Generation MFA_ENC_KEY...
  for /f "delims=" %%k in ('powershell -NoProfile -Command "$rng = [System.Security.Cryptography.RNGCryptoServiceProvider]::new(); $bytes = New-Object byte[] 32; $rng.GetBytes($bytes); $rng.Dispose(); [Convert]::ToBase64String($bytes)"') do set MFA_ENC_KEY=%%k
)

echo [INFO] Lancement serveur...
echo [INFO] MFA_ENC_KEY definie.

REM Lancer le serveur avec la variable d'environnement
start "QCM Server" /D "%cd%" cmd /c "set MFA_ENC_KEY=%MFA_ENC_KEY% && bin\qcm_server.exe --config config\config.toml serve"

REM Attendre un peu que le serveur démarre
timeout /t 2 /nobreak >nul

REM Vérifier si le port est ouvert
netstat -an | findstr "8080" | findstr "LISTENING" >nul
if errorlevel 1 (
  echo [ERREUR] Le serveur n'a pas demarre. Verifiez les logs.
  echo [INFO] Tentative de lancement au premier plan pour voir l'erreur:
  set MFA_ENC_KEY=%MFA_ENC_KEY%
  bin\qcm_server.exe --config config\config.toml serve
  exit /b 1
)

REM Ouvre l'interface web (home)
start "" "http://127.0.0.1:8080/"

echo [OK] Serveur demarre sur http://127.0.0.1:8080
echo [OK] Utilisez stop.bat pour arreter.
exit /b 0
