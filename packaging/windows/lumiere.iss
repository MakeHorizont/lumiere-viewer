[Setup]
AppName=Lumiere Viewer
AppVersion=1.0.0
AppPublisher=MakeHorizont
AppPublisherURL=https://github.com/MakeHorizont/lumiere-viewer
DefaultDirName={localappdata}\LumiereViewer
DefaultGroupName=Lumiere Viewer
UninstallDisplayIcon={app}\lumiere-native.exe
SetupIconFile=..\..\assets\icon.ico
OutputDir=..\..\dist
OutputBaseFilename=lumiere-viewer-windows-x86_64-setup
Compression=lzma2/max
SolidCompression=yes
PrivilegesRequired=lowest
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "setdefault"; Description: "Register image file associations & open Default Apps"; GroupDescription: "File Associations"

[Files]
Source: "..\..\native\target\release\lumiere-native.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Lumiere Viewer"; Filename: "{app}\lumiere-native.exe"
Name: "{group}\Uninstall Lumiere Viewer"; Filename: "{uninstallexe}"
Name: "{userdesktop}\Lumiere Viewer"; Filename: "{app}\lumiere-native.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\lumiere-native.exe"; Parameters: "--install"; Flags: nowait runhidden
Filename: "{app}\lumiere-native.exe"; Parameters: "--set-default"; Tasks: setdefault; Flags: nowait runhidden

[UninstallRun]
Filename: "{app}\lumiere-native.exe"; Parameters: "--uninstall"; Flags: runhidden
