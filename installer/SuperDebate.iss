#define MyAppName "Super Debate"
#define MyAppPublisher "Super Debate"
#define MyAppExeName "super-debate.exe"
#ifndef AppVersion
  #define AppVersion "1.1.0"
#endif

[Setup]
AppId={{BC65DBB4-8DA2-4E1E-8D7D-36AEB2CDA7C1}
AppName={#MyAppName}
AppVersion={#AppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\Super Debate
DefaultGroupName=Super Debate
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=SuperDebate-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\super-debate.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
CloseApplicationsFilter={#MyAppExeName}
RestartApplications=no

[Files]
Source: "..\target\release\super-debate.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\super-debate.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Super Debate"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\super-debate.ico"
Name: "{autodesktop}\Super Debate"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\super-debate.ico"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Opret en genvej på skrivebordet"; GroupDescription: "Ekstra genveje:"; Flags: unchecked

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Start Super Debate"; Flags: nowait
