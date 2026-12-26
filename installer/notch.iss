; The installer described in `specs/structural/installer.md`.

[Setup]
AppName=Notch
AppVersion={#ReadIni(SourcePath + "..\app\Cargo.toml", "package", "version")}
PrivilegesRequired=lowest
DefaultDirName={userpf}\Notch
DisableDirPage=yes
DisableProgramGroupPage=yes
; The code below closes the application: Inno Setup would ask the user.
CloseApplications=no
OutputBaseFilename=notch-setup
SetupIconFile=..\assets\notch.ico

[Files]
Source: "..\app\target\release\notch.exe"; DestDir: "{app}"; Flags: ignoreversion

[Run]
Filename: "{app}\notch.exe"; Flags: nowait

[Registry]
; Written by the application, only deleted here.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Notch"; ValueType: none; Flags: uninsdeletevalue

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\Notch"

[Code]
const
  // The class of the window of the production version.
  WindowClass = 'Notch';
  PROCESS_TERMINATE = $0001;
  SYNCHRONIZE = $00100000;
  // In milliseconds.
  CloseTimeout = 10000;

function GetWindowThreadProcessId(Window: HWND; var ProcessId: DWORD): DWORD;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(Access: DWORD; Inherit: BOOL; ProcessId: DWORD): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function TerminateProcess(Process: THandle; ExitCode: UINT): BOOL;
  external 'TerminateProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: DWORD): DWORD;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';

// Closes the production version, if it runs. It has nothing to save: it writes
// each option when the user chooses it.
procedure CloseApplication;
var
  Window: HWND;
  ProcessId: DWORD;
  Process: THandle;
begin
  Window := FindWindowByClassName(WindowClass);
  if Window = 0 then
    Exit;
  GetWindowThreadProcessId(Window, ProcessId);
  Process := OpenProcess(PROCESS_TERMINATE or SYNCHRONIZE, False, ProcessId);
  if Process = 0 then
    Exit;
  TerminateProcess(Process, 0);
  // Its executable can be replaced or deleted only once it has stopped.
  WaitForSingleObject(Process, CloseTimeout);
  CloseHandle(Process);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseApplication;
  // Nothing prevents the installation.
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    CloseApplication;
end;
