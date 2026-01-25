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

echo [INFO] Lancement serveur...
start "QCM Server" /D "%cd%" "bin\qcm_server.exe" --config "config\config.toml" serve

REM Ouvre l'interface web (home)
start "" "http://127.0.0.1:8080/"

echo [OK] Serveur demarre. Utilisez stop.bat pour arreter.
exit /b 0
