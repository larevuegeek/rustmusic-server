; Installateur Windows de RustMusic Server (Inno Setup 6), construit par la release :
;   ISCC.exe /DAppVersion=0.5.0 /DSourceDir=dist\rustmusic-server-0.5.0-x86_64-pc-windows-msvc
;            /DRepoDir=. /Odist /Frustmusic-server-0.5.0-windows-x64-setup deploy\windows\rustmusic-server.iss
;
; Le serveur se lance comme une application (console) : raccourcis du menu Démarrer, lancement
; à l'ouverture de session au choix, règle du pare-feu pour les autres appareils du réseau.
; Ses données restent dans %APPDATA%\com.larevuegeek.rustmusic-server (comme l'archive .zip) :
; une désinstallation ne les efface pas.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "."
#endif
#ifndef RepoDir
  #define RepoDir "..\.."
#endif

#define AppName "RustMusic Server"
#define AppExe "rustmusic-server.exe"
#define AppUrl "http://localhost:3000"

[Setup]
; Identifiant fixe : les versions suivantes mettent à jour la même installation.
AppId={{043C0517-B26A-4241-9B95-B23812558D5C}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=LaRevueGeeK
AppPublisherURL=https://rustmusic.dev
AppSupportURL=https://github.com/larevuegeek/rustmusic-server/issues
AppUpdatesURL=https://github.com/larevuegeek/rustmusic-server/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile={#RepoDir}\LICENSE
SetupIconFile={#RepoDir}\frontend\static\favicon.ico
UninstallDisplayIcon={app}\{#AppExe}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Le serveur tourne pendant une mise à jour : on propose de le fermer.
CloseApplications=yes

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
french.OpenInterface=Ouvrir l'interface de RustMusic
english.OpenInterface=Open the RustMusic interface
french.StartupTask=Lancer RustMusic Server à l'ouverture de session
english.StartupTask=Start RustMusic Server when I sign in
french.FirewallTask=Autoriser les autres appareils du réseau local (pare-feu, port 3000)
english.FirewallTask=Allow other devices on the local network (firewall, port 3000)
french.LaunchNow=Lancer RustMusic Server maintenant
english.LaunchNow=Start RustMusic Server now

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "{cm:StartupTask}"; Flags: unchecked
Name: "firewall"; Description: "{cm:FirewallTask}"

[Files]
Source: "{#SourceDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\install-service.ps1"; DestDir: "{app}"; Flags: ignoreversion

[INI]
; Raccourci vers l'interface web (fichier .url)
Filename: "{app}\RustMusic.url"; Section: "InternetShortcut"; Key: "URL"; String: "{#AppUrl}"

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"
Name: "{group}\{cm:OpenInterface}"; Filename: "{app}\RustMusic.url"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Flags: runminimized; Tasks: startup

[Run]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#AppName}"" dir=in action=allow program=""{app}\{#AppExe}"" profile=private,domain enable=yes"; Flags: runhidden; Tasks: firewall
Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Description: "{cm:LaunchNow}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#AppName}"""; Flags: runhidden; RunOnceId: "RemoveFirewallRule"

[UninstallDelete]
Type: files; Name: "{app}\RustMusic.url"
