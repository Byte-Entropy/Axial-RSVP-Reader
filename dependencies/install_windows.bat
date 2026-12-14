@echo off
setlocal enabledelayedexpansion

set "SCRIPT_DIR=%~dp0"
for %%I in ("%SCRIPT_DIR%..") do set "REPO_ROOT=%%~fI"

echo ==^> Checking prerequisites for UltraSpeedReader (Windows)...

where cargo >nul 2>nul
if errorlevel 1 (
    echo   [MISSING] Rust toolchain ^(rustc / cargo^).
    echo   Install Rust from: https://rustup.rs
    echo   Also ensure Microsoft C++ Build Tools are installed.
    echo   See dependencies\requirements.txt for full details.
    pause
    exit /b 1
)

echo ==^> Building UltraSpeedReader release binary...
cargo build --release --manifest-path "%REPO_ROOT%\src-tauri\Cargo.toml"
if errorlevel 1 (
    echo.
    echo Build failed. Check dependencies\requirements.txt for required Windows build tools.
    pause
    exit /b 1
)

echo.
echo ==^> Done! Double-click Launch_UltraSpeedReader.vbs in the root folder to start with no terminal window.
pause
exit /b 0
