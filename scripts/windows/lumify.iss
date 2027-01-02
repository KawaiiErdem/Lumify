; Lumify Inno Setup 6 Installer Script
; Clean layout: installs Lumify.exe in {app}\ and helper binaries/assets in {app}\data\
; Per-user install (no admin prompt needed) with Start Menu & optional Desktop shortcuts.

#ifndef MyAppVersion
  #define MyAppVersion "1.0.2"
#endif

#define MyAppName "Lumify"
#define MyAppPublisher "Lumi Studio"
#define MyAppURL "https://github.com/KawaiiErdem/Lumify"
#define MyAppExeName "Lumify.exe"

[Setup]
AppId={{9F3D2A1B-6C4E-4E8B-B21A-7C8E1D5F4A02}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\release-out
OutputBaseFilename=LumifySetup
SetupIconFile=..\..\crates\lumify-desktop\assets\lumify-icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkablealone

[Files]
Source: "..\..\dist\lumify\Lumify.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\lumify\data\*"; DestDir: "{app}\data"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\data\lumify-icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\data\lumify-icon.ico"; Tasks: desktopicon

[Registry]
; Register clickable lumify:// deep links (lumify://jam/..., lumify://blend/...) per-user (no admin required)
Root: HKCU; Subkey: "Software\Classes\lumify"; ValueType: string; ValueName: ""; ValueData: "URL:Lumify Music Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\lumify"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\lumify\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\data\lumify-icon.ico,0"
Root: HKCU; Subkey: "Software\Classes\lumify\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall
