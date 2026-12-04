@echo off
setlocal
cd /d "%~dp0"
echo ==== Wallura (Rust) bauen ====
echo.

where cargo >nul 2>nul
if errorlevel 1 goto nocargo

echo [1/5] Tests der gemeinsamen Logik ...
cargo test -p wallura-core --quiet
if errorlevel 1 goto fail

echo [2/5] Release bauen (Tauri 2, WebView2) ...
cargo build --release --manifest-path app\src-tauri\Cargo.toml
if errorlevel 1 goto fail

echo [3/5] dist\rust zusammenstellen ...
if not exist "dist\rust" mkdir "dist\rust"
copy /y "app\src-tauri\target\release\Wallura.exe" "dist\rust\Wallura.exe" >nul
if errorlevel 1 goto fail
rem WebView2-Loader: MSVC linkt ihn statisch, GNU (z. B. MSYS2) laedt ihn als DLL.
copy /y "app\win64\WebView2Loader.dll" "dist\rust\WebView2Loader.dll" >nul
if errorlevel 1 goto fail
if exist "tools\" (
  if not exist "dist\rust\tools" mkdir "dist\rust\tools"
  copy /y "tools\*" "dist\rust\tools\" >nul
)

echo [4/5] Inno Setup suchen ...
call :findiscc
if defined ISCC goto build
echo Installiere Inno Setup ...
winget install -e --id JRSoftware.InnoSetup --silent --accept-source-agreements --accept-package-agreements
call :findiscc
if defined ISCC goto build
echo.
echo Inno Setup wurde nicht gefunden. Bitte manuell installieren: https://jrsoftware.org/isdl.php
pause
exit /b 1

:build
echo [5/5] Installer erstellen ...
set "APPVER="
for /f "tokens=3" %%v in ('findstr /b "version = " app\src-tauri\Cargo.toml') do set "APPVER=%%~v"
if not defined APPVER set "APPVER=4.2.0"
echo Version: %APPVER%
"%ISCC%" /DAppVer=%APPVER% Wallura-Rust.iss
if errorlevel 1 goto fail

echo.
echo ==== FERTIG ====
echo Dein Installer: %~dp0installer\Wallura-Setup.exe
explorer "%~dp0installer"
pause
exit /b 0

:nocargo
echo Rust fehlt. Bitte einmalig installieren:
echo   winget install -e --id Rustlang.Rustup
echo Danach dieses Fenster schliessen und die Datei NOCH EINMAL starten.
pause
exit /b 0

:fail
echo.
echo Fehler beim Bauen - bitte die Meldungen oben ansehen.
pause
exit /b 1

:findiscc
set "ISCC="
if exist "%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if exist "%ProgramFiles%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
exit /b
