; The installer of the application (specs-v2/structural/installer.md).
; Built by V2/installer/build.ps1, which passes /DAppVersion=<version>.

#ifndef AppVersion
  #error AppVersion is not defined: build with V2/installer/build.ps1
#endif

#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#define StartupApprovedKey "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

[Setup]
; Fixed: identifies the application across versions, so an installation
; replaces the installed one.
AppId={{DE650DC8-FF7C-4E28-B12D-244F91DD18DB}
AppName=Notch
AppVersion={#AppVersion}
; For the current user only, in %LOCALAPPDATA%\Programs\Notch, or in the folder
; of the installed application.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Notch
DisableDirPage=yes
DisableProgramGroupPage=yes
; Created by the application as long as it runs.
AppMutex=Notch
SetupIconFile=..\..\assets\notch.ico
UninstallDisplayIcon={app}\notch.exe
OutputDir=..\target\installer
OutputBaseFilename=notch-setup-{#AppVersion}
WizardStyle=modern

[Tasks]
Name: startatsignin; Description: "Start Notch at sign-in"; Flags: unchecked

[Files]
Source: "..\target\release\notch.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Notch"; Filename: "{app}\notch.exe"

[Run]
Filename: "{app}\notch.exe"; Description: "Launch Notch"; Flags: nowait postinstall skipifsilent

[Registry]
; Start at sign-in on: Windows starts the application, unless the user turned
; it off in the startup settings of Windows, which the second entry undoes.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "Notch"; ValueData: """{app}\notch.exe"""; Tasks: startatsignin
Root: HKCU; Subkey: "{#StartupApprovedKey}"; ValueType: none; ValueName: "Notch"; Flags: deletevalue dontcreatekey; Tasks: startatsignin
; Start at sign-in off.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: none; ValueName: "Notch"; Flags: deletevalue; Tasks: not startatsignin
; Start at sign-in off when the uninstallation ends, whoever turned it on.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: none; ValueName: "Notch"; Flags: uninsdeletevalue
