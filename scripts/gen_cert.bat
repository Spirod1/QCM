@echo off
setlocal
cd /d "%~dp0.."

if not exist "bin\qcm_server.exe" (
  echo [INFO] Binaire absent. Build en cours...
  call "%~dp0build.bat"
  if errorlevel 1 exit /b 1
)

echo [INFO] Generation certificat auto-signe (localhost)...
bin\qcm_server.exe --config config\config.toml gen-cert --host "localhost" --cert "certs\server.crt.pem" --key "certs\server.key.pem"
if errorlevel 1 (
  echo [ERREUR] gen-cert a echoue.
  exit /b 1
)

echo [OK] certs\server.crt.pem + certs\server.key.pem
exit /b 0
