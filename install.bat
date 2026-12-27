@echo off
chcp 65001 >nul
setlocal

set "APP_NAME=SnapSnip Rust"
set "EXE_NAME=snapsnip-rust.exe"
set "INSTALL_DIR=%LOCALAPPDATA%\SnapSnip Rust"

echo ===================================================
echo   Cai dat %APP_NAME%
echo   Trang chu: https://studio.snaplyalbum.com/
echo   Lien he:   admin@snaplyalbum.com
echo ===================================================
echo.

set "SRC_EXE="
if exist "%~dp0%EXE_NAME%" set "SRC_EXE=%~dp0%EXE_NAME%"
if "%SRC_EXE%"=="" if exist "%~dp0target\release\%EXE_NAME%" set "SRC_EXE=%~dp0target\release\%EXE_NAME%"

if "%SRC_EXE%"=="" (
    where cargo >nul 2>&1
    if %errorlevel%==0 (
        echo [1/4] Dang build %EXE_NAME% tu ma nguon Rust...
        pushd "%~dp0"
        cargo build --release
        popd
        if exist "%~dp0target\release\%EXE_NAME%" set "SRC_EXE=%~dp0target\release\%EXE_NAME%"
    )
)

if "%SRC_EXE%"=="" (
    echo [LOI] Khong tim thay %EXE_NAME% va may chua cai Rust/cargo.
    echo Vui long tai ban %EXE_NAME% co san hoac cai Rust tai https://rustup.rs/
    pause
    exit /b 1
)

echo [1/4] Dang dung tien trinh cu (neu co)...
taskkill /f /im "%EXE_NAME%" >nul 2>&1
taskkill /f /im "snaply-snip.exe" >nul 2>&1

echo [2/4] Dang chep file vao "%INSTALL_DIR%"...
if not exist "%INSTALL_DIR%" mkdir "%INSTALL_DIR%"
copy /y "%SRC_EXE%" "%INSTALL_DIR%\%EXE_NAME%" >nul

echo [3/4] Dang dang ky khoi dong cung Windows & tao shortcut...
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "SnapSnipRust" /t REG_SZ /d "\"%INSTALL_DIR%\%EXE_NAME%\"" /f >nul
powershell -NoProfile -Command "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\SnapSnip Rust.lnk'); $s.TargetPath = '%INSTALL_DIR%\%EXE_NAME%'; $s.WorkingDirectory = '%INSTALL_DIR%'; $s.Save()" >nul

echo [4/4] Dang khoi chay %APP_NAME%...
start "" "%INSTALL_DIR%\%EXE_NAME%"

echo.
echo Hoan tat! %APP_NAME% dang chay o khay he thong.
echo - Chup man hinh: Win + Shift + S (hoac Alt + Shift + S)
echo - Mo lich su anh: Win + V
echo.
pause
