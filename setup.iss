[Setup]
SetupIconFile=assets\Aero.ico
AppName=Aero
AppVersion=0.2.0
VersionInfoVersion=0.2.0.0
VersionInfoProductName=Aero
VersionInfoProductTextVersion=0.2.0
DefaultDirName={localappdata}\Programs\Aero
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
OutputDir=dist
#ifdef PortalStable
OutputBaseFilename=AeroSetup
#else
OutputBaseFilename=Setup
#endif
AppPublisher=Aero Author
AppPublisherURL=https://tylerpro09.github.io/aero-web/
DisableReadyPage=no
WizardStyle=modern
ChangesAssociations=yes
Compression=lzma2
UninstallDisplayIcon={app}\Aero.exe
[Languages]
Name: es; MessagesFile: compiler:Languages\Spanish.isl
[Files]
Source: "dist\AeroUpdater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "dist\Aero.exe"; DestDir: "{app}"; DestName: "Aero.exe"; Flags: ignoreversion
Source: "MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsRuntime
[Icons]
Name: "{autodesktop}\Aero"; Filename: "{app}\Aero.exe"; IconFilename: "{app}\Aero.exe"; IconIndex: 0
Name: "{autoprograms}\Aero"; Filename: "{app}\Aero.exe"; IconFilename: "{app}\Aero.exe"; IconIndex: 0
[Registry]
Root: HKCU; Subkey: "Software\Classes\AeroHTML"; ValueType: string; ValueData: "Aero HTML"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AeroHTML"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\AeroHTML\shell\open\command"; ValueType: string; ValueData: """{app}\Aero.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Aero\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Aero"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Aero\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Navegador Aero para Windows"
Root: HKCU; Subkey: "Software\Aero\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "AeroHTML"
Root: HKCU; Subkey: "Software\Aero\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "AeroHTML"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Aero"; ValueData: "Software\Aero\Capabilities"; Flags: uninsdeletevalue
[Run]
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /install"; Check: NeedsRuntime; StatusMsg: "Instalando Microsoft WebView2..."
Filename: "{app}\Aero.exe"; Description: "Abrir Aero"; Flags: postinstall nowait skipifsilent
[Code]
function NeedsRuntime: Boolean;
begin
 Result := not (DirExists(ExpandConstant('{pf32}\Microsoft\EdgeWebView\Application')) or DirExists(ExpandConstant('{localappdata}\Microsoft\EdgeWebView\Application')));
end;
