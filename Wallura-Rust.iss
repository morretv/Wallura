; Inno-Setup-Skript für die Rust-Fassung von Wallura (Tauri 2).
; Gebaut wird es über build_rust.bat:
;   cargo build --release --manifest-path app\src-tauri\Cargo.toml
;   iscc /DAppVer=4.0.0 Wallura-Rust.iss
; Erwartet die fertige App unter dist\rust\ (Wallura.exe, optional tools\).

#ifndef AppVer
  #define AppVer "4.2.2"
#endif

[Setup]
AppName=Wallura
AppVersion={#AppVer}
AppPublisher=MorreTv
AppCopyright=Copyright (C) 2026 MorreTv. MIT-Lizenz.
VersionInfoCompany=MorreTv
VersionInfoCopyright=Copyright (C) 2026 MorreTv. MIT-Lizenz.
DefaultDirName={autopf}\Wallura
DefaultGroupName=Wallura
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=installer
OutputBaseFilename=Wallura-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Mehrgrößige ICO aus 2.3.0 (16–256 px), erzeugt von tools\make_icons.py.
SetupIconFile=assets\icons\wallura.ico
UninstallDisplayIcon={app}\Wallura.exe
ArchitecturesInstallIn64BitMode=x64compatible

#if FileExists(CompilerPath + "Languages\German.isl")
[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
#endif

[Tasks]
Name: "desktopicon"; Description: "Desktop-Verknüpfung erstellen"
Name: "autostart"; Description: "Wallura mit Windows starten"

#if !FileExists(AddBackslash(SourcePath) + "dist\rust\Wallura.exe")
  #error "dist\rust\Wallura.exe fehlt - erst 'build_rust.bat' (oder cargo build --release) ausführen."
#endif

[Files]
Source: "dist\rust\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
; mpv + yt-dlp werden mitgeliefert, wenn tools\ gefüllt ist (python fetch_tools.py).
#if FileExists(AddBackslash(SourcePath) + "tools\mpv.exe")
Source: "tools\*"; DestDir: "{app}\tools"; Flags: ignoreversion recursesubdirs createallsubdirs
#endif

[Icons]
Name: "{autoprograms}\Wallura"; Filename: "{app}\Wallura.exe"; IconFilename: "{app}\Wallura.exe"
Name: "{autodesktop}\Wallura"; Filename: "{app}\Wallura.exe"; IconFilename: "{app}\Wallura.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Wallura"; ValueData: """{app}\Wallura.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\Wallura.exe"; Description: "Wallura jetzt starten"; Flags: nowait postinstall skipifsilent
; Stilles Update aus der App heraus (INSTALLER_ARGS): danach automatisch wieder starten
Filename: "{app}\Wallura.exe"; Parameters: "--minimized"; Flags: nowait; Check: WizardSilent

[Code]
procedure KillApp();
var
  R: Integer;
begin
  Exec('taskkill.exe', '/F /IM Wallura.exe', '', SW_HIDE, ewWaitUntilTerminated, R);
  Exec('taskkill.exe', '/F /IM LiveWall.exe', '', SW_HIDE, ewWaitUntilTerminated, R);
end;

function InitializeSetup(): Boolean;
begin
  KillApp();
  Result := True;
end;

function InitializeUninstall(): Boolean;
begin
  KillApp();
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    if not UninstallSilent then
      if MsgBox('Auch Einstellungen, Downloads und Vorschaubilder löschen?', mbConfirmation, MB_YESNO) = IDYES then
        DelTree(ExpandConstant('{userappdata}\Wallura'), True, True, True);
end;

{ Alte Installation „LiveWall“ still entfernen (Einstellungen und Downloads bleiben, Wallura übernimmt sie). }
procedure CurStepChanged(CurStep: TSetupStep);
var
  S: String;
  R: Integer;
begin
  if CurStep = ssPostInstall then
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\LiveWall_is1', 'UninstallString', S) then
      Exec(RemoveQuotes(S), '/SILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, R);
end;
