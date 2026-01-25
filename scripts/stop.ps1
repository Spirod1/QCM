$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Base = Resolve-Path (Join-Path $Root "..")
$pidFile = Join-Path $Base "server.pid"

if(-not (Test-Path $pidFile)){
  Write-Host "Aucun pidfile trouvé: $pidFile"
  exit 0
}

$pid = Get-Content $pidFile | Select-Object -First 1
if(-not $pid){
  Remove-Item $pidFile -Force
  exit 0
}

try{
  Stop-Process -Id ([int]$pid) -Force
  Write-Host "Process stoppé: $pid"
}catch{
  Write-Host "Impossible d'arrêter PID=$pid (déjà stoppé ?)"
}

Remove-Item $pidFile -Force
