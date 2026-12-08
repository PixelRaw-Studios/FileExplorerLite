@echo off
setlocal
echo ============================================
echo  File Explorer Lite - Native Rust Builder
echo ============================================
where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Rust/Cargo not found. Install from https://rustup.rs
    pause
    exit /b 1
)
rustup target list --installed 2>nul | findstr /C:"x86_64-pc-windows-gnu" >nul
if not errorlevel 1 (
    echo Building Windows 7 SP1+ compatible release binary ^(x86_64-pc-windows-gnu^)...
    cargo build --release --target x86_64-pc-windows-gnu
    if errorlevel 1 (
        echo [ERROR] Build failed.
        pause
        exit /b 1
    )
    echo.
    echo Build complete: target\x86_64-pc-windows-gnu\release\file_explorer_lite.exe
) else (
    echo [WARN] x86_64-pc-windows-gnu target not installed; MSVC build targets Windows 10+ unless linked with YY-Thunks.
    cargo build --release
    if errorlevel 1 (
        echo [ERROR] Build failed.
        pause
        exit /b 1
    )
    echo.
    echo Build complete: target\release\file_explorer_lite.exe
)
pause
