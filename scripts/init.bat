@echo off
setlocal
cd /d "%~dp0.."

if not exist "bin\qcm_server.exe" (
  echo [INFO] Binaire absent. Build en cours...
  call "%~dp0build.bat"
  if errorlevel 1 exit /b 1
)


REM --- Génération secrets si placeholders dans config\config.toml ---
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$cfg='config\config.toml';" ^
  "$raw=Get-Content $cfg -Raw;" ^
  "$pattern1='root_secret_b64\s*=\s*\"([^\"]+)\"';" ^
  "$pattern2='ed25519_seed_b64\s*=\s*\"([^\"]+)\"';" ^
  "$m1=[regex]::Match($raw,$pattern1);" ^
  "$m2=[regex]::Match($raw,$pattern2);" ^
  "$root= if($m1.Success){$m1.Groups[1].Value}else{''};" ^
  "$seed= if($m2.Success){$m2.Groups[1].Value}else{''};" ^
  "$needs= ($root -match '^A{16,}=?$') -or ($seed -match '^A{16,}=?$');" ^
  "if($needs){" ^
  "  Write-Host 'Secrets placeholder detectes -> generation...';" ^
  "  function gen(){ $b=New-Object byte[] 32; [System.Security.Cryptography.RandomNumberGenerator]::Fill($b); [Convert]::ToBase64String($b) }" ^
  "  $newRoot=gen; $newSeed=gen;" ^
  "  $raw=$raw -replace 'root_secret_b64\s*=\s*\"[^\"]*\"', ('root_secret_b64 = \"' + $newRoot + '\"');" ^
  "  $raw=$raw -replace 'ed25519_seed_b64\s*=\s*\"[^\"]*\"', ('ed25519_seed_b64 = \"' + $newSeed + '\"');" ^
  "  Set-Content -Path $cfg -Value $raw -NoNewline;" ^
  "}"


echo [INFO] Init DB + comptes (+ exemples)
bin\qcm_server.exe --config config\config.toml init
if errorlevel 1 (
  echo [ERREUR] Init a echoue.
  exit /b 1
)

echo [OK] Init termine.
exit /b 0
