\
param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

function Invoke-PostJson($url, $headers, $obj, $timeoutSec=15){
  $json = $obj | ConvertTo-Json -Depth 10 -Compress
  return Invoke-RestMethod -Method Post -Uri $url -Headers $headers -ContentType "application/json" -Body $json -TimeoutSec $timeoutSec
}

function Expect-Http409($scriptBlock){
  try{
    & $scriptBlock
    throw "Attendu HTTP 409, mais requête OK"
  }catch{
    $msg = $_.Exception.Message
    if($msg -notmatch "409"){
      throw "Attendu HTTP 409, obtenu: $msg"
    }
  }
}

function Expect-Http403($scriptBlock){
  try{
    & $scriptBlock
    throw "Attendu HTTP 403, mais requête OK"
  }catch{
    $msg = $_.Exception.Message
    if($msg -notmatch "403"){
      throw "Attendu HTTP 403, obtenu: $msg"
    }
  }
}

function B64([byte[]]$bytes){
  return [Convert]::ToBase64String($bytes)
}

function HmacSha256B64([byte[]]$key, [byte[]]$msg){
  $h = New-Object System.Security.Cryptography.HMACSHA256($key)
  try{
    return B64($h.ComputeHash($msg))
  }finally{
    $h.Dispose()
  }
}

Write-Host "Login..."
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username;password=$Password} | ConvertTo-Json)
$token = $login.session_token
if(-not $token){ throw "Token manquant" }
$authHeaders = @{ "Authorization" = "Bearer $token" }

Write-Host "Liste exams..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $authHeaders
if(-not $exams -or $exams.Count -lt 1){ throw "Aucun examen disponible" }
$ev = $exams[0].exam_version_id

Write-Host "PREOPEN..."
$pre = Invoke-PostJson "$BaseUrl/exam/$ev/preopen" $authHeaders @{}
$attempt_id = $pre.attempt_id
if(-not $attempt_id){ throw "attempt_id manquant" }

Write-Host "READY..."
$ready = Invoke-PostJson "$BaseUrl/exam/$ev/ready" $authHeaders @{attempt_id=$attempt_id; client_now_ms=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()}
$writer = $ready.writer_token
$hb_secret_b64 = $ready.heartbeat_secret_b64
if(-not $writer){ throw "writer_token manquant" }
if(-not $hb_secret_b64){ throw "heartbeat_secret_b64 manquant" }

$key = [Convert]::FromBase64String($hb_secret_b64)

function SignUnlock([string]$attemptId, [UInt64]$seq, [Int64]$want){
  $s = "$attemptId|$seq|$want"
  $bytes = [System.Text.Encoding]::UTF8.GetBytes($s)
  return HmacSha256B64 $key $bytes
}

$headersUnlock = @{
  "Authorization" = "Bearer $token"
  "x-writer-token" = $writer
}

Write-Host "Test 1: demander window 10 directement (refus 403)..."
$seq = [UInt64]1
Expect-Http403 {
  $h = SignUnlock $attempt_id $seq 10
  Invoke-PostJson "$BaseUrl/exam/$ev/unlock_window" $headersUnlock @{attempt_id=$attempt_id; want_window_index=10; client_seq=$seq; hmac_b64=$h} | Out-Null
}

Write-Host "Test 2: demander window 0 (OK)..."
$seq = [UInt64]2
$h0 = SignUnlock $attempt_id $seq 0
$u0 = Invoke-PostJson "$BaseUrl/exam/$ev/unlock_window" $headersUnlock @{attempt_id=$attempt_id; want_window_index=0; client_seq=$seq; hmac_b64=$h0}
if(-not $u0.ok){ throw "unlock 0 non ok" }

Write-Host "Test 3: demander window 1 (OK)..."
$seq = [UInt64]3
$h1 = SignUnlock $attempt_id $seq 1
$u1 = Invoke-PostJson "$BaseUrl/exam/$ev/unlock_window" $headersUnlock @{attempt_id=$attempt_id; want_window_index=1; client_seq=$seq; hmac_b64=$h1}
if(-not $u1.ok){ throw "unlock 1 non ok" }

Write-Host "Test 4: rejeu même seq (409)..."
Expect-Http409 {
  $h1b = SignUnlock $attempt_id ([UInt64]3) 1
  Invoke-PostJson "$BaseUrl/exam/$ev/unlock_window" $headersUnlock @{attempt_id=$attempt_id; want_window_index=1; client_seq=([UInt64]3); hmac_b64=$h1b} | Out-Null
}

Write-Host "OK - unlock window strict + anti-rejeu"
