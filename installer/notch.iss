; The installer described in `specs/structural/installer.md`.

#define Version ReadIni(SourcePath + "..\app\Cargo.toml", "package", "version")

[Setup]
AppId={{078E982D-0EB8-4E3D-8203-856ECBB69E6C}
AppName=Notch
AppVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={userpf}\Notch
; An installed application can be in a folder that the user chose.
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
; The code below closes the application: Inno Setup would ask the user.
CloseApplications=no
OutputBaseFilename=notch-setup-{#Version}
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
  // The class of the window of a program that the application replaces.
  ReplacedWindowClass = 'NotchIsland';
  WM_CLOSE = $0010;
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

// Closes the program of the window of this class, if there is one. It has
// nothing to save: it writes each option when the user chooses it. When Ask is
// true, the program first gets the time to close by itself.
procedure CloseProgram(ClassName: String; Ask: Boolean);
var
  Window: HWND;
  ProcessId: DWORD;
  Process: THandle;
begin
  Window := FindWindowByClassName(ClassName);
  if Window = 0 then
    Exit;
  GetWindowThreadProcessId(Window, ProcessId);
  Process := OpenProcess(PROCESS_TERMINATE or SYNCHRONIZE, False, ProcessId);
  if Process = 0 then
    Exit;
  if Ask then begin
    PostMessage(Window, WM_CLOSE, 0, 0);
    WaitForSingleObject(Process, CloseTimeout);
  end;
  // It fails without effect when the program has already stopped.
  TerminateProcess(Process, 0);
  // Its executable can be replaced or deleted only once it has stopped.
  WaitForSingleObject(Process, CloseTimeout);
  CloseHandle(Process);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseProgram(WindowClass, False);
  // Closed by force, it would leave its icon in the notification area.
  CloseProgram(ReplacedWindowClass, True);
  // Nothing prevents the installation.
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    CloseProgram(WindowClass, False);
end;
