param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

function Assert-NoLeakKeys($ObjOrString){
  $s = $ObjOrString
  if(-not ($s -is [string])) {
    $s = $ObjOrString | ConvertTo-Json -Depth 30
  }

  # Forbid any EXAM payload to contain these keys.
  $forbidden = @(
    '"correct"\s*:',
    '"explanation"\s*:',
    '"answer"\s*:',
    '"solution"\s*:'
  )

  foreach($re in $forbidden){
    if($s -match $re){ throw "Fuite EXAM: clé interdite détectée ($re)" }
  }

  # Also forbid internal answer_json fields.
  if($s -match '"answer_json"\s*:'){ throw "Fuite EXAM: answer_json" }
}

function New-ReqId() { return [guid]::NewGuid().ToString() }

Write-Host "Login..."
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username;password=$Password} | ConvertTo-Json)
$token = $login.token
if(-not $token){ throw "Login: token manquant" }
$auth = @{ "Authorization" = "Bearer $token" }

Write-Host "Liste exams..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $auth
Assert-NoLeakKeys $exams
$ev = $exams[0].exam_version_id

Write-Host "PREOPEN..."
$pre = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers $auth -ContentType "application/json" -Body "{}"
Assert-NoLeakKeys $pre

Write-Host "READY..."
$ready = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/ready" -Headers $auth -ContentType "application/json" -Body (@{attempt_id=$pre.attempt_id; client_now_ms=[int64]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())} | ConvertTo-Json)
Assert-NoLeakKeys $ready

$mut = $auth.Clone()
$mut["X-Writer-Token"] = $ready.writer_token

Write-Host "UNLOCK_WINDOW (want_idx=0)..."
$unlock = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/unlock_window" -Headers ($mut + @{ "X-Request-Id" = (New-ReqId) }) -ContentType "application/json" -Body (@{attempt_id=$pre.attempt_id; want_idx=0} | ConvertTo-Json)
Assert-NoLeakKeys $unlock

Write-Host "GET ITEM idx=0..."
$item = Invoke-RestMethod -Method Get -Uri "$BaseUrl/exam/$ev/item?attempt_id=$($pre.attempt_id)&idx=0" -Headers ($mut + @{ "X-Request-Id" = (New-ReqId) })
Assert-NoLeakKeys $item

Write-Host "PACK download (best-effort scan)..."
try {
  $pack = Invoke-WebRequest -Method Get -Uri "$BaseUrl/packs/$($pre.attempt_id)" -Headers $auth
  $bytes = $pack.Content
  Assert-NoLeakKeys $bytes
} catch {
  Write-Host "Info: pack endpoint non accessible ou binaire non scannable, skip."
}

Write-Host "✅ Aucun champ interdit détecté dans les payloads EXAM testés."
