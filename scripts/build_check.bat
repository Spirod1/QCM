@echo off
setlocal

REM build_check: fast CI-like local check.
REM Usage:
REM   build_check.bat
REM   set STRICT=1 & build_check.bat        => treat warnings as errors
REM   set SKIP_FMT=1 & build_check.bat      => skip rustfmt
REM   set SKIP_TESTS=1 & build_check.bat    => skip cargo test

cd /d "%~dp0\.."

echo [INFO] rustc:
rustc -V
echo [INFO] cargo:
cargo -V

if /I "%STRICT%"=="1" (
  echo [INFO] STRICT=1 => -Dwarnings
  set "RUSTFLAGS=-Dwarnings"
)

if /I "%SKIP_FMT%"=="1" (
  echo [INFO] SKIP_FMT=1 => skip cargo fmt
) else (
  where rustfmt >nul 2>&1
  if errorlevel 1 (
    echo [WARN] rustfmt not found; skipping cargo fmt --check
  ) else (
    echo [INFO] cargo fmt --check
    cargo fmt --all -- --check
    if errorlevel 1 goto :err
  )
)

echo [INFO] cargo check --all-targets
cargo check --all-targets
if errorlevel 1 goto :err

if /I "%SKIP_TESTS%"=="1" (
  echo [INFO] SKIP_TESTS=1 => skip cargo test
) else (
  echo [INFO] cargo test
  cargo test
  if errorlevel 1 goto :err
)

echo [INFO] cargo build --release
cargo build --release
if errorlevel 1 goto :err

echo [OK] build_check complete.
exit /b 0

:err
echo [ERREUR] build_check failed.
exit /b 1
