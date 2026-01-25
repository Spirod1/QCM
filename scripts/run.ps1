param(
  [string]$Config = "..\config\config.toml"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Base = Resolve-Path (Join-Path $Root "..")
$Exe = Join-Path $Base "bin\qcm_server.exe"
$Cfg = Resolve-Path (Join-Path $Root $Config)

if(-not (Test-Path $Exe)){
  Write-Error "Executable introuvable: $Exe`nConstruisez sous Windows: cargo build --release puis copiez target\release\qcm_server.exe dans /bin."
  exit 1
}

$pidFile = Join-Path $Base "server.pid"

Write-Host "Lancement serveur..."
$p = Start-Process -FilePath $Exe -ArgumentList "--config `"$Cfg`" serve" -WorkingDirectory $Base -PassThru -NoNewWindow
$p.Id | Set-Content -Path $pidFile -Encoding ascii
Write-Host "OK. PID=$($p.Id) (pidfile: $pidFile)"
