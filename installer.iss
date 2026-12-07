; Inno Setup script for File Converter
; Compile with: ISCC "installer.iss"

[Setup]
AppName=File Converter
AppVersion=0.5.0
AppPublisher=mauselol
AppPublisherURL=https://github.com/mauselol/FileConverter
AppSupportURL=https://github.com/mauselol/FileConverter/issues
AppUpdatesURL=https://github.com/mauselol/FileConverter/releases
DefaultDirName={pf}\FileConverter
DefaultGroupName=File Converter
SetupIconFile=assets\app.ico
UninstallDisplayIcon={app}\fileconverterrust.exe
AllowNoIcons=yes
LicenseFile=LICENSE
OutputDir=.
OutputBaseFilename=FileConverter-Setup-0.5.0
Compression=lzma
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
; The application binary and the Explorer CommandStore entries are 64-bit.
; 64-bit install mode puts it in the native Program Files folder, and the
; architecture limit keeps Setup off 32-bit Windows. Requires Inno Setup 6.3+.
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\fileconverterrust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "ffprobe.exe"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; Declarative cleanup runs even if the application executable is missing or
; cannot start during uninstall. The app's --unregister-shell remains the
; primary cleanup path.
Root: HKLM64; Subkey: "Software\Classes\*\shell\File Converter Images"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Classes\*\shell\File Converter Videos"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Classes\*\shell\File Converter Audio"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Classes\SystemFileAssociations\image\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Classes\SystemFileAssociations\video\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Classes\SystemFileAssociations\audio\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.PNG"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.JPG"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.WEBP"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.BMP"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.GIF"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.TIFF"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.AVIF"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.MP4"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.MKV"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.WEBM"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.AVI"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.MOV"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.MP3"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.M4A"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.AAC"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.OPUS"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.WAV"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.FLAC"; Flags: uninsdeletekey dontcreatekey
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\FileConverter.OGG"; Flags: uninsdeletekey dontcreatekey
; Older builds wrote per-user perceived-type and per-extension menus. The app
; removes these too, but the uninstaller must clean them even if the exe cannot run.
Root: HKCU64; Subkey: "Software\Classes\SystemFileAssociations\image\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\SystemFileAssociations\video\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\SystemFileAssociations\audio\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.jpg\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.jpeg\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.png\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.webp\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.bmp\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.tiff\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.tif\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.gif\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.ico\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.heic\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.avif\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.mp4\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.mkv\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.webm\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.avi\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.mov\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.wmv\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.flv\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.m4v\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.mpeg\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.mpg\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.ts\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.m2ts\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.mp3\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.wav\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.flac\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.ogg\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.aac\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.m4a\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.opus\shell\File Converter"; Flags: uninsdeletekey dontcreatekey
Root: HKCU64; Subkey: "Software\Classes\.wma\shell\File Converter"; Flags: uninsdeletekey dontcreatekey

[Icons]
Name: "{group}\File Converter"; Filename: "{app}\fileconverterrust.exe"
Name: "{autodesktop}\File Converter"; Filename: "{app}\fileconverterrust.exe"; Tasks: desktopicon

[Run]
; Register the Explorer context menu even if the user skips the post-install launch.
Filename: "{app}\fileconverterrust.exe"; Parameters: "--register-shell"; Flags: runhidden waituntilterminated
Filename: "{app}\fileconverterrust.exe"; Description: "{cm:LaunchProgram,File Converter}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Remove the machine-wide Explorer menus before the executable is deleted.
Filename: "{app}\fileconverterrust.exe"; Parameters: "--unregister-shell"; Flags: runhidden waituntilterminated

[UninstallDelete]
Type: files; Name: "{app}\*.*"
