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
    & $scriptBlock | Out-Null
    throw "Attendu HTTP 409, mais requête OK"
  }catch{
    $msg = $_.Exception.Message
    if($msg -notmatch "409"){
      throw "Attendu HTTP 409, obtenu: $msg"
    }
  }
}

function B64([byte[]]$bytes){
  return [Convert]::ToBase64String($bytes)
}

function Sha256B64([byte[]]$bytes){
  $sha = [System.Security.Cryptography.SHA256]::Create()
  try{
    return B64($sha.ComputeHash($bytes))
  }finally{
    $sha.Dispose()
  }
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
$attempt = $pre.attempt_id
if(-not $attempt){ throw "attempt_id manquant" }

Write-Host "READY..."
$ready = Invoke-PostJson "$BaseUrl/exam/$ev/ready" $authHeaders @{attempt_id=$attempt; client_now_ms=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()}
$writer = $ready.writer_token
$hbSecretB64 = $ready.heartbeat_secret_b64
if(-not $writer){ throw "writer_token manquant" }
if(-not $hbSecretB64){ throw "heartbeat_secret_b64 manquant" }

$writerHeaders = @{ "Authorization" = "Bearer $token"; "x-writer-token" = $writer }

$key = [Convert]::FromBase64String($hbSecretB64)

function Send-HB([UInt64]$seq){
  $now = [Int64][DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $visible = 0
  $window = 0
  $viol = 0
  $payloadStr = '{"v":1,"visible_q_index":0,"window_index":0,"violations_local":0}'
  $payloadHashB64 = Sha256B64([System.Text.Encoding]::UTF8.GetBytes($payloadStr))
  $msgStr = "$attempt|$seq|$now|$visible|$window|$payloadHashB64"
  $hmacB64 = HmacSha256B64($key, [System.Text.Encoding]::UTF8.GetBytes($msgStr))
  $body = @{
    attempt_id = $attempt
    seq = $seq
    client_now_ms = $now
    visible_q_index = $visible
    window_index = $window
    violations_local = $viol
    payload_hash_b64 = $payloadHashB64
    hmac_b64 = $hmacB64
  }
  return Invoke-PostJson "$BaseUrl/exam/$ev/heartbeat" $writerHeaders $body 15
}

Write-Host "HB seq=1 (ok)..."
$hb1 = Send-HB 1
if(-not $hb1.ok){ throw "HB1 pas ok" }

Write-Host "HB seq=1 (replay) => 409..."
Expect-Http409 { Send-HB 1 }

Write-Host "HB seq=2 (ok)..."
$hb2 = Send-HB 2
if(-not $hb2.ok){ throw "HB2 pas ok" }

Write-Host "HB seq=0 (out-of-order) => 409..."
Expect-Http409 { Send-HB 0 }

Write-Host "Simule timeout (> 10s)..."
Start-Sleep -Seconds 11

Write-Host "HB seq=3 => doit forcer lockdown..."
$hb3 = Send-HB 3
if(-not $hb3.server_lockdown){
  throw "Attendu server_lockdown=true après timeout"
}

Write-Host "OK - heartbeat signé, séquencé, anti-rejeu, lockdown sur trou."
