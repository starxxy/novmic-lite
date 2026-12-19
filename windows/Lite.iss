[Setup]
SourceDir={#ProjectRoot}
AppId={{DA61F5B2-7EAA-4358-A451-B67AF13E3010}
AppName=novmic Lite
AppVerName=novmic Lite 3.0.3
AppVersion=3.0.3
AppMutex=Local\NovmicLiteDesktop
AppPublisher=9hao.maker
AppCopyright=© 2026 9hao.maker (@starxxy)
VersionInfoCompany=9hao.maker
VersionInfoCopyright=© 2026 9hao.maker (@starxxy)
VersionInfoVersion=3.0.3.0
VersionInfoProductName=novmic Lite
DefaultDirName={userpf}\NovmicLite3
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DisableProgramGroupPage=yes
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\NovmicLite.exe
LicenseFile=target\LicenseSetup.txt
OutputDir=target
OutputBaseFilename=novmic-Lite-Setup-v3.0.3
WizardStyle=modern
Compression=lzma2/fast
SolidCompression=yes
[Languages]
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
[Tasks]
Name: "desktop"; Description: "创建桌面快捷方式"; Flags: unchecked
[Files]
Source: "target\NovmicLite\*"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\novmic Lite 3"; Filename: "{app}\NovmicLite.exe"
Name: "{userdesktop}\novmic Lite 3"; Filename: "{app}\NovmicLite.exe"; Tasks: desktop
[Run]
Filename: "{app}\NovmicLite.exe"; Description: "启动 novmic Lite"; Flags: postinstall nowait skipifsilent
