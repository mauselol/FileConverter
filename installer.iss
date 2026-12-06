; Inno Setup script for File Converter
; Compile with: ISCC "installer.iss"

[Setup]
AppName=File Converter
AppVersion=0.4.0
AppPublisher=mauselol
AppPublisherURL=https://github.com/mauselol/FileConverter
AppSupportURL=https://github.com/mauselol/FileConverter/issues
AppUpdatesURL=https://github.com/mauselol/FileConverter/releases
DefaultDirName={pf}\FileConverter
DefaultGroupName=File Converter
AllowNoIcons=yes
LicenseFile=LICENSE
OutputDir=.
OutputBaseFilename=FileConverter-Setup-0.4.0
Compression=lzma
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\fileconverterrust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "ffprobe.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\File Converter"; Filename: "{app}\fileconverterrust.exe"
Name: "{autodesktop}\File Converter"; Filename: "{app}\fileconverterrust.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\fileconverterrust.exe"; Description: "{cm:LaunchProgram,File Converter}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\*.*"
