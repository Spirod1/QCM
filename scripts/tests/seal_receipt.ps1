param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

function B64Decode([string]$s) {
  return [Convert]::FromBase64String($s)
}

function HmacSha256B64([byte[]]$key, [string]$msg) {
  $h = New-Object System.Security.Cryptography.HMACSHA256
  $h.Key = $key
  $bytes = [System.Text.Encoding]::UTF8.GetBytes($msg)
  $mac = $h.ComputeHash($bytes)
  return [Convert]::ToBase64String($mac)
}

Write-Host "Login..."
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username;password=$Password} | ConvertTo-Json)
$token = $login.session_token
if(-not $token){ throw "Token manquant" }
$auth = @{ "Authorization" = "Bearer $token" }

Write-Host "Liste exams..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $auth
if(-not $exams -or $exams.Count -lt 1){ throw "Aucun exam" }
$ev = $exams[0].exam_version_id

Write-Host "PREOPEN..."
$pre = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers $auth -ContentType "application/json" -Body (@{} | ConvertTo-Json)
$attempt = $pre.attempt_id
if(-not $attempt){ throw "attempt_id manquant" }

Write-Host "READY..."
$clientNow = [Int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
$ready = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/ready" -Headers $auth -ContentType "application/json" -Body (@{attempt_id=$attempt; client_now_ms=$clientNow} | ConvertTo-Json)
$writer = $ready.writer_token
$hb = $ready.heartbeat_secret_b64
if(-not $writer){ throw "writer_token manquant" }
if(-not $hb){ throw "heartbeat_secret_b64 manquant" }
$hbKey = B64Decode $hb

$clientSeq = 1
$reason = "manual"
$msg = "$attempt|$clientSeq|$reason"
$hmacB64 = HmacSha256B64 $hbKey $msg

$headers = @{ "Authorization"="Bearer $token"; "X-Writer-Token"=$writer }

Write-Host "SEAL #1..."
$seal1 = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/seal" -Headers $headers -ContentType "application/json" -Body (@{attempt_id=$attempt; client_seq=$clientSeq; hmac_b64=$hmacB64; reason=$reason} | ConvertTo-Json)

Write-Host "SEAL #2 (idempotent)..."
$seal2 = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/seal" -Headers $headers -ContentType "application/json" -Body (@{attempt_id=$attempt; client_seq=$clientSeq; hmac_b64=$hmacB64; reason=$reason} | ConvertTo-Json)

if($seal1.receipt_json -ne $seal2.receipt_json){ throw "Receipt JSON différent entre deux seals" }
if($seal1.receipt_sig_b64 -ne $seal2.receipt_sig_b64){ throw "Signature différente entre deux seals" }
if($seal1.kid -ne $seal2.kid){ throw "kid différent" }

Write-Host "Fetch /public/keys..."
$keys = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/keys"
$pub = $keys.ed25519_public_key_b64
if(-not $pub){ throw "ed25519_public_key_b64 manquant" }

# Verify signature via Rust bin (no deps heavy).
$receiptBytes = [System.Text.Encoding]::UTF8.GetBytes($seal1.receipt_json)
$receiptB64 = [Convert]::ToBase64String($receiptBytes)

Write-Host "Verify signature..."
Push-Location (Split-Path -Parent $PSScriptRoot) | Out-Null
# now in scripts/, go to repo root
Pop-Location | Out-Null
$repoRoot = Resolve-Path "$PSScriptRoot/../.."
Push-Location $repoRoot | Out-Null

cargo run --quiet --bin verify_receipt -- --receipt-b64 $receiptB64 --sig-b64 $seal1.receipt_sig_b64 --pub-b64 $pub
if($LASTEXITCODE -ne 0){ throw "Verification signature FAILED" }

Pop-Location | Out-Null
Write-Host "OK: seal receipt stable + signature vérifiée."
