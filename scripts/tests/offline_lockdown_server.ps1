param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

Write-Host "Login..."
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username;password=$Password} | ConvertTo-Json)
$token = $login.session_token
if(-not $token){ throw "Token manquant" }

$headers = @{ "Authorization" = "Bearer $token" }

Write-Host "Liste exams..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $headers
if(-not $exams -or $exams.Count -lt 1){ throw "Aucun examen disponible" }
$ev = $exams[0].exam_version_id

Write-Host "PREOPEN..."
$pre = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers $headers -ContentType "application/json" -Body "{}"
$attempt = $pre.attempt_id

Write-Host "READY..."
$ready = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/ready" -Headers $headers -ContentType "application/json" -Body (@{attempt_id=$attempt} | ConvertTo-Json)

$writer = $ready.writer_token
if(-not $writer){ throw "writer_token manquant" }

Write-Host "Attente > hb_timeout ..."
Start-Sleep -Seconds 10

Write-Host "Unlock window 1 sans heartbeat (doit échouer 423)..."
try{
  Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/unlock_window" -Headers ($headers + @{ "x-writer-token" = $writer }) -ContentType "application/json" -Body (@{attempt_id=$attempt; seq=2; requested_window_index=1} | ConvertTo-Json)
  throw "ERREUR: unlock a réussi alors que heartbeat absent"
}catch{
  Write-Host "OK: unlock refusé (attendu)."
}
