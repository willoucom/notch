; Notch installer (spec INS). Built by installer/build.ps1, which passes
; /DAppVersion=<version> (from Cargo.toml, or from the release tag in CI).

#ifndef AppVersion
  #error AppVersion is not defined: build with installer/build.ps1
#endif

[Setup]
; Fixed: identifies Notch across versions, so an upgrade replaces it in place.
AppId={{078E982D-0EB8-4E3D-8203-856ECBB69E6C}
AppName=Notch
AppVersion={#AppVersion}
AppVerName=Notch {#AppVersion}
AppPublisher=Notch
AppPublisherURL=https://github.com/willoucom/notch
VersionInfoVersion={#AppVersion}
; Per-user install, no elevation prompt (INS AC1). {autopf} is
; %LOCALAPPDATA%\Programs in a per-user install.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Notch
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=notch-setup-{#AppVersion}
SetupIconFile=..\app\assets\notch.ico
UninstallDisplayIcon={app}\notch.exe
UninstallDisplayName=Notch
; The task is pre-checked from the registry instead (see CurPageChanged).
UsePreviousTasks=no
; Fallback only: Notch is closed by the [Code] below first.
CloseApplications=force
RestartApplications=no
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: startatsignin; Description: "Start Notch at sign-in"; Flags: unchecked

[Files]
Source: "..\app\target\release\notch.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Notch"; Filename: "{app}\notch.exe"

[Run]
Filename: "{app}\notch.exe"; Description: "Launch Notch"; Flags: nowait postinstall skipifsilent
; An update started by Notch itself (spec UPD) is silent: start Notch again.
Filename: "{app}\notch.exe"; Flags: nowait; Check: Relaunch

[Code]
const
  // Same keys and value name as app/src/autostart.rs (spec SKL).
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  StartupApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  ValueName = 'Notch';
  // Window class of the island (app/src/island.rs).
  IslandClass = 'NotchIsland';
  WM_CLOSE = $0010;

var
  TasksPageShown: Boolean;

// Closes a running Notch through its normal exit path (tray icon removed),
// waiting up to 5 s (INS AC5, AC6). Settings are saved on every change, so
// nothing is lost.
procedure CloseNotch;
var
  Wnd: HWND;
  Waited: Integer;
begin
  Wnd := FindWindowByClassName(IslandClass);
  if Wnd = 0 then
    Exit;
  PostMessage(Wnd, WM_CLOSE, 0, 0);
  Waited := 0;
  while (FindWindowByClassName(IslandClass) <> 0) and (Waited < 5000) do
  begin
    Sleep(100);
    Waited := Waited + 100;
  end;
end;

procedure DeleteStartAtSignIn;
begin
  RegDeleteValue(HKCU, RunKey, ValueName);
  RegDeleteValue(HKCU, StartupApprovedKey, ValueName);
end;

// Same rule as autostart::is_enabled: the Run value exists and Windows does
// not mark it as turned off (odd first byte of the StartupApproved value).
function StartAtSignInEnabled: Boolean;
var
  Flag: AnsiString;
begin
  Result := RegValueExists(HKCU, RunKey, ValueName);
  if Result and RegQueryBinaryValue(HKCU, StartupApprovedKey, ValueName, Flag) and (Length(Flag) > 0) then
    Result := (Ord(Flag[1]) and 1) = 0;
end;

// Pre-checks the task when Notch is already set to start at sign-in, so an
// upgrade shows and keeps the current choice, including one made in the
// settings panel or in Windows Settings (INS AC3, AC4).
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpSelectTasks) and not TasksPageShown then
  begin
    TasksPageShown := True;
    if StartAtSignInEnabled then
      WizardSelectTasks('startatsignin');
  end;
end;

// /RELAUNCH=1 on the command line: given by Notch's update (spec UPD).
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|0}') = '1';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseNotch;
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    Exit;
  if WizardIsTaskSelected('startatsignin') then
  begin
    RegWriteStringValue(HKCU, RunKey, ValueName, '"' + ExpandConstant('{app}\notch.exe') + '"');
    // A previous "off" from Windows Settings would override the choice.
    RegDeleteValue(HKCU, StartupApprovedKey, ValueName);
  end
  // A silent install without /TASKS never showed the choice: leave it as it is.
  else if TasksPageShown then
    DeleteStartAtSignIn;
end;

function InitializeUninstall: Boolean;
begin
  CloseNotch;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;
  DeleteStartAtSignIn;
  // Keeping the settings is the default answer, and the silent one (INS AC7).
  if not UninstallSilent then
    if SuppressibleMsgBox('Also delete your Notch settings?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      DelTree(ExpandConstant('{userappdata}\Notch'), True, True, True);
end;
