param(
  [string]$AdminUser = "",
  [string]$AdminPass = "",
  [string]$GraderUser = "",
  [string]$GraderPass = "",
  [string]$StudentUser = "",
  [string]$StudentPass = "",
  [switch]$WithExamples = $false
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Base = Resolve-Path (Join-Path $Root "..")
$Exe = Join-Path $Base "bin\qcm_server.exe"
$Cfg = Join-Path $Base "config\config.toml"

function New-RandomB64([int]$n){
  $bytes = New-Object byte[] $n
  [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
  return [Convert]::ToBase64String($bytes)
}

# Generate secrets if config still has placeholders (all "A")
if(Test-Path $Cfg){
  $raw = Get-Content $Cfg -Raw
  $root = (Select-String -InputObject $raw -Pattern 'root_secret_b64\s*=\s*"([^"]+)"' -AllMatches).Matches | Select-Object -First 1 | ForEach-Object { $_.Groups[1].Value }
  $seed = (Select-String -InputObject $raw -Pattern 'ed25519_seed_b64\s*=\s*"([^"]+)"' -AllMatches).Matches | Select-Object -First 1 | ForEach-Object { $_.Groups[1].Value }
  $needs = $false
  if($root -and $root -match '^A{16,}=?$' ){ $needs = $true }
  if($seed -and $seed -match '^A{16,}=?$' ){ $needs = $true }
  if($needs){
    Write-Host "Secrets placeholder détectés dans config.toml -> génération..."
    $newRoot = New-RandomB64 32
    $newSeed = New-RandomB64 32
    $raw = [regex]::Replace($raw, 'root_secret_b64\s*=\s*"[^"]*"', 'root_secret_b64 = "' + $newRoot + '"' )
    $raw = [regex]::Replace($raw, 'ed25519_seed_b64\s*=\s*"[^"]*"', 'ed25519_seed_b64 = "' + $newSeed + '"' )
    Set-Content -Path $Cfg -Value $raw -NoNewline
  }
}


if(-not (Test-Path $Exe)){
  Write-Error "Executable introuvable: $Exe`nConstruisez sous Windows: cargo build --release puis copiez target\release\qcm_server.exe dans /bin."
  exit 1
}

function New-B64Secret([int]$len=32){
  $bytes = New-Object byte[] $len
  [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
  return [Convert]::ToBase64String($bytes)
}

# Replace secrets in config (root_secret + ed25519 seed)
$rootSecret = New-B64Secret 32
$seed = New-B64Secret 32

Write-Host "Mise à jour secrets dans config.toml ..."
$content = Get-Content $Cfg -Raw
$content = $content -replace '(?m)^\s*root_secret_b64\s*=.*$', "root_secret_b64 = `"$rootSecret`""
$content = $content -replace '(?m)^\s*ed25519_seed_b64\s*=.*$', "ed25519_seed_b64 = `"$seed`""
Set-Content -Path $Cfg -Value $content -Encoding utf8

Write-Host "Init DB..."
$args = @("--config", $Cfg, "init")

# Only add user credentials if provided
if($AdminUser -and $AdminPass){
  $args += @("--admin-user", $AdminUser, "--admin-pass", $AdminPass)
}
if($GraderUser -and $GraderPass){
  $args += @("--grader-user", $GraderUser, "--grader-pass", $GraderPass)
}
if($StudentUser -and $StudentPass){
  $args += @("--student-user", $StudentUser, "--student-pass", $StudentPass)
}

if($WithExamples){
  $args += @("--with-examples", "true")
}else{
  $args += @("--with-examples", "false")
}

& $Exe @args

if(-not $AdminUser){
  Write-Host ""
  Write-Host "IMPORTANT: Aucun compte par defaut cree." -ForegroundColor Yellow
  Write-Host "Au premier lancement, utilisez l'interface web pour creer le compte administrateur." -ForegroundColor Yellow
  Write-Host ""
}

Write-Host "OK."
