@echo off
setlocal

echo [INFO] Arret serveur (taskkill)...
taskkill /IM qcm_server.exe /F >nul 2>nul

echo [OK] (Si plusieurs instances tournaient, elles ont ete stoppees.)
exit /b 0
