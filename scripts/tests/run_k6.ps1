param(
  [string]$Script = "load_burst_k6.js",
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [int]$Vus = 200,
  [string]$Duration = "2m"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path

if(-not (Get-Command k6 -ErrorAction SilentlyContinue)){
  Write-Error "k6 non trouvé. Installez k6 puis relancez. (https://k6.io)"
  exit 1
}

$env:BASE_URL = $BaseUrl
$env:VUS = $Vus
$env:DURATION = $Duration

k6 run (Join-Path $Root $Script)
