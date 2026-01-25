param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!"
)

$ErrorActionPreference = "Stop"

$zeroHmac = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="

Write-Host "Login..."
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username;password=$Password} | ConvertTo-Json)
$token = $login.session_token
if(-not $token){ throw "Token manquant" }

$headers = @{ "Authorization" = "Bearer $token" }

Write-Host "Liste exams..."
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers $headers
if(-not $exams -or $exams.Count -lt 1){ throw "Aucun examen disponible" }
$ev = $exams[0].exam_version_id

Write-Host "PREOPEN (1)..."
$pre1 = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers $headers -ContentType "application/json" -Body "{}"
$attempt1 = $pre1.attempt_id
if(-not $attempt1){ throw "attempt_id manquant (preopen 1)" }

Write-Host "PREOPEN (2) -> doit retourner la même tentative non scellée..."
$pre2 = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers $headers -ContentType "application/json" -Body "{}"
$attempt2 = $pre2.attempt_id
if($attempt2 -ne $attempt1){ throw "Invariance cassée: preopen 2 a créé une nouvelle tentative ($attempt1 != $attempt2)" }

Write-Host "SEAL sans ACTIVE -> doit échouer (423/409)..."
try {
  $h2 = @{ "Authorization" = "Bearer $token"; "X-Writer-Token" = "dummy" }
  Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/seal" -Headers $h2 -ContentType "application/json" -Body (@{attempt_id=$attempt1; client_seq=1; hmac_b64=$zeroHmac; reason="test"} | ConvertTo-Json)
  throw "Seal a réussi alors que la tentative n'est pas ACTIVE"
} catch {
  $resp = $_.Exception.Response
  if(-not $resp){ throw $_ } # erreur locale
  $status = [int]$resp.StatusCode
  if($status -ne 423 -and $status -ne 409){
    throw "Status inattendu: $status (attendu 423 ou 409)"
  }
  Write-Host "OK: seal refusé (HTTP $status)"
}

Write-Host "OK - Attempt state machine invariants vérifiés."
