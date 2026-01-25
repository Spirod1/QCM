param(
  [string]$BaseUrl = "http://127.0.0.1:8080"
)

$ErrorActionPreference = "Stop"

function Require-Header($Headers, [string]$Name){
  if(-not $Headers[$Name]){
    throw "Header manquant: $Name"
  }
}

Write-Host "GET $BaseUrl/ ..."
$r = Invoke-WebRequest -Uri "$BaseUrl/" -UseBasicParsing
Require-Header $r.Headers "Content-Security-Policy"
Require-Header $r.Headers "X-Content-Type-Options"
Require-Header $r.Headers "X-Frame-Options"
Require-Header $r.Headers "Referrer-Policy"

$csp = $r.Headers["Content-Security-Policy"]
Write-Host "CSP:" $csp
if($csp -notmatch "script-src 'self'"){ throw "CSP: script-src absent ou trop permissif" }
if($csp -match "unsafe-inline"){ throw "CSP: unsafe-inline détecté" }

Write-Host "OK headers page."

Write-Host "GET $BaseUrl/public/keys ..."
$k = Invoke-WebRequest -Uri "$BaseUrl/public/keys" -UseBasicParsing
Require-Header $k.Headers "Cache-Control"
if($k.Headers["Cache-Control"] -notmatch "no-store"){ throw "Cache-Control attendu: no-store" }

Write-Host "✅ Headers OK"
