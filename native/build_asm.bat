@echo off
REM native/build_asm.bat
REM Build script for SIMD assembly on Windows x64

echo Building SIMD assembly for Windows x64...

REM Check for ML64 (MASM)
where ml64 >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo ERROR: ML64 (MASM) not found. Install Visual Studio Build Tools.
    exit /b 1
)

REM Create output directory
if not exist "target\asm" mkdir target\asm

REM Assemble
echo Assembling simd_memcmp.asm...
ml64 /c /Fo"target\asm\simd_memcmp.obj" src\simd_memcmp.asm
if %ERRORLEVEL% neq 0 (
    echo ERROR: Assembly failed
    exit /b 1
)

REM Create static library
echo Creating static library...
lib /OUT:"target\asm\simd_native.lib" target\asm\simd_memcmp.obj
if %ERRORLEVEL% neq 0 (
    echo ERROR: Library creation failed
    exit /b 1
)

echo Build successful: target\asm\simd_native.lib
