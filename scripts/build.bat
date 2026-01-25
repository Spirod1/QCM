@echo off
setlocal
cd /d "%~dp0.."

where cargo >nul 2>nul
if errorlevel 1 (
  echo [ERREUR] cargo introuvable. Installez Rust via rustup ^(https://rustup.rs^) puis relancez.
  exit /b 1
)

echo [INFO] Build release...
cargo build --release
if errorlevel 1 (
  echo [ERREUR] Echec compilation.
  exit /b 1
)

if not exist "bin" mkdir "bin" >nul 2>nul
copy /y "target\release\qcm_server.exe" "bin\qcm_server.exe" >nul
if errorlevel 1 (
  echo [ERREUR] Impossible de copier target\release\qcm_server.exe vers bin\
  exit /b 1
)

echo [OK] bin\qcm_server.exe
exit /b 0
