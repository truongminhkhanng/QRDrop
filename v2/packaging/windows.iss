[Setup]
AppId=com.qrdrop.app.v2
AppName=QRDrop V2
AppVersion={#AppSemVer}
DefaultDirName={localappdata}\Programs\QRDrop V2
DefaultGroupName=QRDrop V2
UninstallDisplayIcon={app}\QRDrop.exe
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=QRDrop-V2-Windows-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#Binary}"; DestDir: "{app}"; DestName: "QRDrop.exe"; Flags: ignoreversion
Source: "..\crates\qrdrop-desktop\assets\NotoSans-OFL.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\QRDrop V2"; Filename: "{app}\QRDrop.exe"

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
