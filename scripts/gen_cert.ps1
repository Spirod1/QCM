param(
  [string]$Host = "localhost"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Base = Resolve-Path (Join-Path $Root "..")
$Exe = Join-Path $Base "bin\qcm_server.exe"
$Cfg = Join-Path $Base "config\config.toml"

if(-not (Test-Path $Exe)){
  Write-Error "Executable introuvable: $Exe"
  exit 1
}

Write-Host "Génération certificat auto-signé..."
& $Exe --config $Cfg gen-cert --host $Host --cert (Join-Path $Base "certs\server.crt.pem") --key (Join-Path $Base "certs\server.key.pem")
Write-Host "OK."
