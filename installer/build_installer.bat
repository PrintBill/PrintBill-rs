@echo off
setlocal EnableExtensions
cd /d "%~dp0.."
set "ROOT=%CD%"

echo ============================================
echo  PrintBill (Rust) - Windows build
echo ============================================

where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] cargo not found.
    echo Install Rust with the MSVC toolchain: https://rustup.rs
    exit /b 1
)

echo [1/3] Building the release executable...
cargo build --release
if errorlevel 1 (
    echo [ERROR] cargo build failed.
    exit /b 1
)

echo [2/3] Staging files...
if not exist "dist\PrintBillRust" mkdir "dist\PrintBillRust"
copy /y "target\release\printbill.exe" "dist\PrintBillRust\PrintBill.exe" >nul
copy /y "LICENSE" "dist\PrintBillRust\LICENSE" >nul
copy /y "THIRD_PARTY_NOTICES.md" "dist\PrintBillRust\THIRD_PARTY_NOTICES.md" >nul
if not exist "dist\PrintBillRust\PrintBill.exe" (
    echo [ERROR] dist\PrintBillRust\PrintBill.exe was not created.
    exit /b 1
)

echo [3/3] Building the installer with Inno Setup...
set "ISCC="
set "PF86=%ProgramFiles(x86)%"
for %%D in ("%PF86%" "%ProgramFiles%" "%LOCALAPPDATA%\Programs") do (
    if not defined ISCC if exist "%%~D\Inno Setup 6\ISCC.exe" set "ISCC=%%~D\Inno Setup 6\ISCC.exe"
)
if not defined ISCC (
    echo [ERROR] Inno Setup 6 not found.
    echo Install it with: winget install --id JRSoftware.InnoSetup -e
    exit /b 1
)

"%ISCC%" /Qp "installer\PrintBill.iss"
if errorlevel 1 (
    echo [ERROR] Inno Setup build failed.
    exit /b 1
)

echo.
echo ============================================
echo  Done
echo ============================================
echo  Executable : %ROOT%\target\release\printbill.exe
echo  Installer  : %ROOT%\dist\PrintBill-Setup-1.1.0.exe
echo ============================================
exit /b 0
