param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

function Invoke-PostJson($url, $headers, $obj, $timeoutSec=15){
  $json = $obj | ConvertTo-Json -Depth 20 -Compress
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

function B64([byte[]]$bytes){ [Convert]::ToBase64String($bytes) }

function HmacSha256B64([byte[]]$key, [byte[]]$msg){
  $h = New-Object System.Security.Cryptography.HMACSHA256($key)
  try{ B64($h.ComputeHash($msg)) } finally { $h.Dispose() }
}

Write-Host "Login..."
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username;password=$Password} | ConvertTo-Json)
$token = $login.session_token
$headers = @{ "Authorization" = "Bearer $token" }

Write-Host "Pick exam..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $headers
$ev = $exams[0]
$examVersionId = $ev.exam_version_id

Write-Host "Preopen..."
$pre = Invoke-PostJson "$BaseUrl/exam/$examVersionId/preopen" $headers @{}
$attemptId = $pre.attempt_id

Write-Host "Ready..."
$ready = Invoke-PostJson "$BaseUrl/exam/$examVersionId/ready" $headers @{attempt_id=$attemptId; client_now_ms=[Int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())}
$writer = $ready.writer_token
$hbSecret = [Convert]::FromBase64String($ready.heartbeat_secret_b64)

$headersExam = @{
  "Authorization"="Bearer $token"
  "X-Writer-Token"=$writer
}

function Send-Event([UInt64]$seq, [string]$type){
  $ts = [Int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
  $msg = "$attemptId|$seq|$type|$ts"
  $hmac = HmacSha256B64 $hbSecret ([System.Text.Encoding]::UTF8.GetBytes($msg))
  Invoke-PostJson "$BaseUrl/exam/$examVersionId/event" $headersExam @{
    attempt_id=$attemptId
    seq=$seq
    hmac_b64=$hmac
    event_type=$type
    event_ts_ms=$ts
    meta=@{ test="replay" }
  } | Out-Null
}

Write-Host "Event seq=1 OK..."
Send-Event 1 "focus_lost"

Write-Host "Replay same seq=1 must 409..."
Expect-Http409 { Send-Event 1 "focus_lost" }

Write-Host "Event seq=2 OK..."
Send-Event 2 "copy_attempt"

Write-Host "Out-of-order seq=0 must 409..."
Expect-Http409 { Send-Event 0 "copy_attempt" }

Write-Host "OK replay_event"
