Param(
  [switch]$Strict
)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

Write-Host "[INFO] rustc:"
rustc -V
Write-Host "[INFO] cargo:"
cargo -V

if ($Strict) {
  Write-Host "[INFO] -Strict => -Dwarnings"
  $env:RUSTFLAGS = "-Dwarnings"
}

Write-Host "[INFO] cargo fmt --check"
cargo fmt --all -- --check

Write-Host "[INFO] cargo check --all-targets"
cargo check --all-targets

Write-Host "[INFO] cargo test"
cargo test

Write-Host "[INFO] cargo build --release"
cargo build --release

Write-Host "[OK] build_check complete."
