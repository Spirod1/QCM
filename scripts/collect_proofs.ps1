Param(
  [string]$Timestamp = $(Get-Date -Format "yyyyMMdd_HHmm")
)

$ErrorActionPreference = "Stop"

function Log([string]$msg) { Write-Host "[collect_proofs] $msg" }

$root = Join-Path "artifacts\proofs" $Timestamp
$bundle = "artifacts\proofs_bundle_$Timestamp.zip"

New-Item -ItemType Directory -Force -Path $root | Out-Null

# 1) Copy known artifact outputs (best-effort).
$dirs = @(
  "artifacts\perf",
  "artifacts\load",
  "artifacts\security",
  "artifacts\restore",
  "artifacts\logs",
  "artifacts\metrics",
  "artifacts\proofs_extra",
  "tools\load\results",
  "k6\results"
)

foreach ($d in $dirs) {
  if (Test-Path $d) {
    Log "copy dir: $d"
    Copy-Item -Recurse -Force $d (Join-Path $root (Split-Path $d -Leaf))
  }
}

# 2) Copy report templates for filling.
$reports = Join-Path $root "reports"
New-Item -ItemType Directory -Force -Path $reports | Out-Null

$tpl = @{
  "docs\proofs\load-test-report-template.md" = "load-test-report.md"
  "docs\proofs\restore-drill-report-template.md" = "restore-drill-report.md"
  "docs\proofs\security-validation-report-template.md" = "security-validation-report.md"
}

foreach ($k in $tpl.Keys) {
  if (Test-Path $k) {
    Copy-Item -Force $k (Join-Path $reports $tpl[$k])
  }
}
# Copy any other templates conservatively
Get-ChildItem -Path "docs\proofs" -Filter "*template*.md" -ErrorAction SilentlyContinue | ForEach-Object {
  Copy-Item -Force $_.FullName (Join-Path $reports $_.Name)
}

# 3) Copy config used
$configDest = Join-Path $root "config"
New-Item -ItemType Directory -Force -Path $configDest | Out-Null
Get-ChildItem -Path "config" -Filter "*.toml" -ErrorAction SilentlyContinue | ForEach-Object {
  Copy-Item -Force $_.FullName $configDest
}

# 4) Env snapshot
$envOut = Join-Path $root "env_snapshot.txt"
$ci = Get-ComputerInfo
$osv = [System.Environment]::OSVersion.VersionString
$mem = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1

@"
timestamp: $(Get-Date -Format o)
pwd: $(Get-Location)
os: $osv

=== computer ===
$($ci | Out-String)

=== cpu ===
$($cpu | Out-String)

=== ram_bytes ===
$mem

=== disks ===
$((Get-PSDrive -PSProvider FileSystem | Out-String))

=== limits ===
(no ulimit on Windows)

=== rust/cargo (if available) ===
$(try { & rustc -V } catch { "" })
$(try { & cargo -V } catch { "" })
"@ | Set-Content -Encoding UTF8 $envOut

# 5) Manifest.json (path, size, sha256)
$manifest = Join-Path $root "MANIFEST.json"
$files = Get-ChildItem -Recurse -File -Path $root | Where-Object { $_.Name -ne "MANIFEST.json" } | ForEach-Object {
  $rel = $_.FullName.Substring((Resolve-Path $root).Path.Length + 1).Replace("\","/")
  $hash = (Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLower()
  [PSCustomObject]@{ path = $rel; size = $_.Length; sha256 = $hash }
}

$obj = [PSCustomObject]@{
  created_at = (Get-Date -Format o)
  root = $root.Replace("\","/")
  files = $files
}

$obj | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 $manifest

# 6) Archive
New-Item -ItemType Directory -Force -Path "artifacts" | Out-Null
if (Test-Path $bundle) { Remove-Item -Force $bundle }
Compress-Archive -Path $root -DestinationPath $bundle

Log "bundle created: $bundle"
Log "Fill reports in: $reports"
