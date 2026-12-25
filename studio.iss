#define Product "Haru Dual-Agent Studio - Antigravity"
#define Exe "HaruDualAgentStudio.exe"
[Setup]
AppId={{570237B3-E85F-4EC1-9705-57AA45A945D4}
AppName={#Product}
AppVersion={#Version}
VersionInfoVersion={#Version}.0
AppPublisher=le9k
#ifdef InternalSigning
SignTool=haru
SignedUninstaller=yes
#endif
DefaultDirName={localappdata}\Programs\Haru Studio Antigravity
DefaultGroupName={#Product}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=Haru.ico
UninstallDisplayIcon={app}\{#Exe}
WizardStyle=modern
OutputDir={#Release}
OutputBaseFilename=Haru-Studio-Antigravity-{#Version}-Setup-x64
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
SetupLogging=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Excludes: "\Workspace\*,history.json,.haru-pet"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Payload}\Workspace\*"; DestDir: "{app}\Workspace"; Flags: recursesubdirs onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{group}\{#Product}"; Filename: "{app}\{#Exe}"; WorkingDir: "{app}"
Name: "{group}\Instructions"; Filename: "{app}\HUONG-DAN.txt"
Name: "{autodesktop}\{#Product}"; Filename: "{app}\{#Exe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Exe}"; Description: "Launch {#Product}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent
