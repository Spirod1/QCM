param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [string]$Username = "student",
  [string]$Password = "student123!",
  [string]$DbPath = "db/qcm.sqlite"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$proj = Resolve-Path (Join-Path $root "..\..")
$db = Join-Path $proj $DbPath

function B64Decode([string]$s) { [Convert]::FromBase64String($s) }
function B64Encode([byte[]]$b) { [Convert]::ToBase64String($b) }

function HmacSha256B64([byte[]]$key, [string]$msg) {
  $h = New-Object System.Security.Cryptography.HMACSHA256
  $h.Key = $key
  $bytes = [System.Text.Encoding]::UTF8.GetBytes($msg)
  $mac = $h.ComputeHash($bytes)
  return (B64Encode $mac)
}

# login
$login = Invoke-RestMethod -Method Post -Uri "$BaseUrl/login" -ContentType "application/json" -Body (@{username=$Username; password=$Password} | ConvertTo-Json)
$token = $login.session_token
if(-not $token){ throw "session_token manquant" }

# pick exam
$exams = Invoke-RestMethod -Method Get -Uri "$BaseUrl/public/exams" -Headers @{Authorization="Bearer $token"}
if(-not $exams -or $exams.Count -lt 1){ throw "aucun exam public" }
$ev = $exams[0].exam_version_id

# preopen
$pre = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/preopen" -Headers @{Authorization="Bearer $token"} -ContentType "application/json" -Body "{}"
$attempt = $pre.attempt_id
if(-not $attempt){ throw "attempt_id manquant" }

# ready (client_now_ms)
$clientNow = [int64]([DateTimeOffset]::Now.ToUnixTimeMilliseconds())
$ready = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/ready" -Headers @{Authorization="Bearer $token"} -ContentType "application/json" -Body (@{attempt_id=$attempt; client_now_ms=$clientNow} | ConvertTo-Json)
$writer = $ready.writer_token
$hbKey = B64Decode $ready.heartbeat_secret_b64
if(-not $writer){ throw "writer_token manquant" }

# seal with durable semantics must be true BEFORE response
$seq = 1
$reason = "manual_finish"
$msg = "$attempt|$seq|$reason"
$hmacB64 = HmacSha256B64 $hbKey $msg

$seal = Invoke-RestMethod -Method Post -Uri "$BaseUrl/exam/$ev/seal" -Headers @{Authorization="Bearer $token"; "x-writer-token"=$writer} -ContentType "application/json" -Body (@{attempt_id=$attempt; client_seq=$seq; hmac_b64=$hmacB64; reason=$reason} | ConvertTo-Json)
if(-not $seal.receipt_sig_b64){ throw "seal: receipt_sig_b64 manquant" }

# Immediately verify DB has receipt row (durability: commit done before response)
$env:QCM_DB_PATH = "$db"
$env:QCM_ATTEMPT_ID = "$attempt"
python - << 'PY'
import os, sqlite3, sys, base64, json
db_path = os.environ["QCM_DB_PATH"]
attempt_id = os.environ["QCM_ATTEMPT_ID"]
con = sqlite3.connect(db_path)
cur = con.cursor()
cur.execute("SELECT payload_b64, sig_b64, created_at_ms FROM attempt_seal_receipts WHERE attempt_id=?", (attempt_id,))
row = cur.fetchone()
if not row:
    print("FAIL_MISSING_RECEIPT")
    sys.exit(2)
payload = base64.b64decode(row[0]).decode("utf-8")
# basic sanity: receipt json must include attempt_id
if attempt_id not in payload:
    print("FAIL_BAD_PAYLOAD")
    sys.exit(3)
print("OK_DURABLE_RECEIPT_PRESENT", row[2])
PY
