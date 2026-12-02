@echo off
cd /d "%~dp0"
echo ==== Wallura 3.0 (C#/.NET) - Installer bauen ====
echo.

where dotnet >nul 2>nul
if errorlevel 1 goto nodotnet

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
echo [1/4] Tools (mpv, yt-dlp) laden ...
where py >nul 2>nul
if errorlevel 1 (python fetch_tools.py) else (py fetch_tools.py)
if errorlevel 1 goto fail

echo [2/4] Wallura.exe bauen (self-contained, Einzeldatei) ...
for /f "delims=" %%v in ('powershell -NoProfile -Command "([xml](Get-Content Directory.Build.props)).Project.PropertyGroup.Version"') do set "APPVER=%%v"
if "%APPVER%"=="" set "APPVER=3.0.0"
echo Version: %APPVER%
dotnet publish src\Wallura.App\Wallura.App.csproj -c Release -r win-x64 --self-contained true -p:Version=%APPVER% -p:DebugType=none -o dist\Wallura
if errorlevel 1 goto fail

echo [3/4] Pruefen ...
if not exist "dist\Wallura\Wallura.exe" goto fail

echo [4/4] Installer erstellen ...
"%ISCC%" /DAppVer=%APPVER% Wallura.iss
if errorlevel 1 goto fail

echo.
echo ==== FERTIG ====
echo Dein Installer: %~dp0installer\Wallura-Setup.exe
explorer "%~dp0installer"
pause
exit /b 0

:nodotnet
echo Das .NET 10 SDK fehlt - installiere es mit winget ...
winget install -e --id Microsoft.DotNet.SDK.10 --silent --accept-source-agreements --accept-package-agreements
echo.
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
