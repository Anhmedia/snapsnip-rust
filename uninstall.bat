@echo off
chcp 65001 >nul
setlocal

set "APP_NAME=SnapSnip Rust"
set "EXE_NAME=snapsnip-rust.exe"
set "INSTALL_DIR=%LOCALAPPDATA%\SnapSnip Rust"

echo Dang go cai dat %APP_NAME%...
taskkill /f /im "%EXE_NAME%" >nul 2>&1
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "SnapSnipRust" /f >nul 2>&1

if exist "%USERPROFILE%\Desktop\SnapSnip Rust.lnk" del /f /q "%USERPROFILE%\Desktop\SnapSnip Rust.lnk"
if exist "%INSTALL_DIR%" rmdir /s /q "%INSTALL_DIR%"

echo Da go cai dat %APP_NAME% hoan tat. (Anh da chup trong Pictures\Screenshots van duoc giu nguyen.)
pause
