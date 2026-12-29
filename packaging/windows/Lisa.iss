#define RepoRoot AddBackslash(SourcePath) + "..\.."
#define AppVersion GetEnv("LISA_VERSION")
#if AppVersion == ""
  #define AppVersion "0.9.0"
#endif

[Setup]
AppId={{A6D4EE7B-5CC8-4BB6-A522-0A39E4B86F50}
AppName=Lisa Browser
AppVersion={#AppVersion}
AppVerName=Lisa Browser {#AppVersion}
AppPublisher=Lisa Browser contributors
AppCopyright=Copyright (C) 2026 Lisa Browser contributors
AppComments=Браузер Lisa на Rust и WebView2
DefaultDirName={localappdata}\Programs\LisaBrowser
DefaultGroupName=Lisa Browser
DisableProgramGroupPage=yes
DisableDirPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
OutputDir={#RepoRoot}\dist
OutputBaseFilename=Lisa-Browser-Setup-{#AppVersion}
SetupIconFile={#RepoRoot}\assets\lisa.ico
UninstallDisplayName=Lisa Browser
UninstallDisplayIcon={app}\lisa.exe
; AppVersion above is shown automatically in Windows Apps & Features / Programs and Features.
LicenseFile={#RepoRoot}\LICENSE
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
ChangesAssociations=yes
SetupLogging=yes
VersionInfoProductName=Lisa Browser
VersionInfoCompany=Lisa Browser contributors
VersionInfoCopyright=Copyright (C) 2026 Lisa Browser contributors

[Tasks]
Name: "desktopicon"; Description: "Создать значок на рабочем столе"; GroupDescription: "Дополнительные ярлыки:"; Flags: unchecked

[Files]
Source: "{#RepoRoot}\target\release\lisa.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\UPSTREAM.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autodesktop}\Lisa Browser"; Filename: "{app}\lisa.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
; Lisa sets its AppUserModelID, Start Menu shortcut and browser registration itself.
Filename: "{app}\lisa.exe"; Parameters: "--install"; Flags: runhidden waituntilterminated; StatusMsg: "Регистрация Lisa в Windows..."
Filename: "{app}\lisa.exe"; Description: "Запустить Lisa Browser"; Flags: postinstall nowait skipifsilent

[UninstallRun]
; Remove protocol/default-app registration and Start Menu shortcut before the EXE is deleted.
Filename: "{app}\lisa.exe"; Parameters: "--uninstall"; Flags: runhidden waituntilterminated skipifdoesntexist
