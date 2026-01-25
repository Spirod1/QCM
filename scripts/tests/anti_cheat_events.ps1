param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

function B64Decode([string]$s) { return [Convert]::FromBase64String($s) }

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
$headers = @{ "Authorization"="Bearer $token" }

Write-Host "Liste exams..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $headers
if(-not $exams -or $exams.Count -lt 1){ throw "Aucun examen disponible" }
$ev = $exams[0].exam_version_id

Write-Host "PREOPEN..."
$pre = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers $headers -ContentType "application/json" -Body (@{} | ConvertTo-Json)
$attempt = $pre.attempt_id
if(-not $attempt){ throw "attempt_id manquant" }

Write-Host "READY..."
$ready = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/ready" -Headers $headers -ContentType "application/json" -Body (@{attempt_id=$attempt; client_now_ms=[int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())} | ConvertTo-Json)
$writer = $ready.writer_token
$hb = $ready.heartbeat_secret_b64
if(-not $writer){ throw "writer_token manquant" }
if(-not $hb){ throw "heartbeat_secret_b64 manquant" }
$hbKey = B64Decode $hb
$headers2 = @{ "Authorization"="Bearer $token"; "X-Writer-Token"=$writer }

function SendEvent([int64]$seq, [string]$type){
  $ts = [int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
  $msg = "$attempt|$seq|$type|$ts"
  $hmac = HmacSha256B64 $hbKey $msg
  return Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/event" -Headers $headers2 -ContentType "application/json" -Body (@{
    attempt_id=$attempt;
    seq=$seq;
    hmac_b64=$hmac;
    event_type=$type;
    event_ts_ms=$ts;
    meta=@{src="test"}
  } | ConvertTo-Json -Depth 10)
}

Write-Host "EVENT #1..."
$r1 = SendEvent 1 "copy_attempt"
if(-not $r1.ok){ throw "event1 not ok" }
Write-Host ("violations=" + $r1.violations + " warning=" + $r1.warning)

Write-Host "EVENT #2..."
$r2 = SendEvent 2 "paste_attempt"
if(-not $r2.ok){ throw "event2 not ok" }
Write-Host ("violations=" + $r2.violations + " warning=" + $r2.warning)

Write-Host "EVENT #3..."
$r3 = SendEvent 3 "fullscreen_exit"
if(-not $r3.ok){ throw "event3 not ok" }
Write-Host ("violations=" + $r3.violations + " sealed=" + $r3.sealed)

if(-not $r3.sealed){
  throw "Expected auto-seal at seq=3 (check cfg exam.autosell_threshold)"
}

Write-Host "OK: auto-seal triggered."
