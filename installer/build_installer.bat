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
cargo build --release --locked
if errorlevel 1 (
    echo [ERROR] cargo build failed.
    exit /b 1
)

echo [2/3] Staging files...
if exist "dist\PrintBillRust" rmdir /s /q "dist\PrintBillRust"
mkdir "dist\PrintBillRust"
copy /y "target\release\printbill.exe" "dist\PrintBillRust\PrintBill.exe" >nul
copy /y "LICENSE" "dist\PrintBillRust\LICENSE" >nul
copy /y "THIRD_PARTY_NOTICES.md" "dist\PrintBillRust\THIRD_PARTY_NOTICES.md" >nul
if not exist "dist\PrintBillRust\PrintBill.exe" (
    echo [ERROR] dist\PrintBillRust\PrintBill.exe was not created.
    exit /b 1
)
if exist "dist\PrintBillRust\*.db" (
    echo [ERROR] A database file was found in the installer staging folder.
    exit /b 1
)
if exist "dist\PrintBillRust\*.sqlite" (
    echo [ERROR] A database file was found in the installer staging folder.
    exit /b 1
)
if exist "dist\PrintBillRust\Database" (
    echo [ERROR] A Database folder was found in the installer staging folder.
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
echo  Installer  : %ROOT%\dist\PrintBill-Setup-1.6.1.exe
echo ============================================
exit /b 0
