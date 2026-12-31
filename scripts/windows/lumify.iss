; Lumify Inno Setup 6 Installer Script
; Builds a per-user Windows installer (no admin prompt required) with Start Menu
; shortcut, optional Desktop shortcut, embedded Lumify icon, bundled yt-dlp.exe,
; and clean Add/Remove Programs uninstall support.

#ifndef MyAppVersion
  #define MyAppVersion "1.0.1"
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
OutputBaseFilename=Lumify-Setup-v{#MyAppVersion}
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
Source: "..\..\dist\lumify\yt-dlp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\lumify\lumify-icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\lumify\lumify-icon.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\lumify-icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\lumify-icon.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
