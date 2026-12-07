#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
[Setup]
AppId={{A1D749F8-5346-464C-8847-25A117DD9970}
AppName=SubsGen
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\SubsGen
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=SubsGen-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\bin\subsgen-desktop.exe
[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{autoprograms}\SubsGen"; Filename: "{app}\bin\subsgen-desktop.exe"
[Run]
Filename: "{app}\bin\subsgen-desktop.exe"; Description: "Open SubsGen"; Flags: nowait postinstall skipifsilent
