[Setup]
AppId=AeroMotorDev
AppName=Aero Dev
AppVersion=0.3.3
AppPublisher=Aero
DefaultDirName={localappdata}\Programs\Aero Dev
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\Aero.ico
UninstallDisplayIcon={app}\Aero.exe
OutputDir=dist
OutputBaseFilename=AeroDevSetup-0.3.3-x64
WizardStyle=modern
Compression=lzma2
RestartApplications=no
[Languages]
Name: es; MessagesFile: compiler:Languages\Spanish.isl
[Files]
Source: "AeroUpdater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "Aero.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "AeroMotor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "LEEME.md"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autodesktop}\Aero Dev"; Filename: "{app}\Aero.exe"; Parameters: "--channel=Dev"; WorkingDir: "{app}"
Name: "{autoprograms}\Aero Dev"; Filename: "{app}\Aero.exe"; Parameters: "--channel=Dev"; WorkingDir: "{app}"
[Run]
Filename: "{app}\Aero.exe"; Parameters: "--channel=Dev --profile-picker"; Description: "Abrir perfiles de Aero Dev"; Flags: postinstall nowait skipifsilent unchecked
