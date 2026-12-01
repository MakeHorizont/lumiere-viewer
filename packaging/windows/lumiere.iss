#ifndef Arch
  #define Arch "x86_64"
#endif
#ifndef BinPath
  #define BinPath "..\..\native\target\release\lumiere-native.exe"
#endif
#ifndef AppVer
  #define AppVer "1.0.10"
#endif

[Setup]
AppName=Lumiere Viewer
AppVersion={#AppVer}
AppPublisher=MakeHorizont
AppPublisherURL=https://github.com/MakeHorizont/lumiere-viewer
AppSupportURL=https://github.com/MakeHorizont/lumiere-viewer/issues
DefaultDirName={localappdata}\LumiereViewer
DefaultGroupName=Lumiere Viewer
UninstallDisplayIcon={app}\lumiere-native.exe
SetupIconFile=..\..\assets\icon.ico
WizardImageFile=..\..\assets\wizard_banner.bmp
WizardSmallImageFile=..\..\assets\wizard_small.bmp
OutputDir=..\..\dist
OutputBaseFilename=lumiere-viewer-windows-{#Arch}-setup
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
Compression=lzma2/max
SolidCompression=yes
PrivilegesRequired=lowest
WizardStyle=modern
DisableProgramGroupPage=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[CustomMessages]
english.AssocGroup=File Associations:
english.SetDefaultTask=Register image formats & open Windows Default Apps
english.LaunchApp=Launch Lumiere Viewer
russian.AssocGroup=Ассоциации файлов:
russian.SetDefaultTask=Зарегистрировать форматы и открыть Приложения по умолчанию
russian.LaunchApp=Запустить Lumiere Viewer
spanish.AssocGroup=Asociaciones de archivos:
spanish.SetDefaultTask=Registrar formatos de imagen y abrir Aplicaciones predeterminadas
spanish.LaunchApp=Iniciar Lumiere Viewer
german.AssocGroup=Dateizuordnungen:
german.SetDefaultTask=Bildformate registrieren & Standard-Apps offnen
german.LaunchApp=Lumiere Viewer starten
japanese.AssocGroup=ファイル関連付け:
japanese.SetDefaultTask=画像形式を登録して「既定のアプリ」を開く
japanese.LaunchApp=Lumiere Viewer を起動

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "setdefault"; Description: "{cm:SetDefaultTask}"; GroupDescription: "{cm:AssocGroup}"

[Files]
Source: "{#BinPath}"; DestDir: "{app}"; DestName: "lumiere-native.exe"; Flags: ignoreversion

[Icons]
Name: "{group}\Lumiere Viewer"; Filename: "{app}\lumiere-native.exe"
Name: "{group}\Uninstall Lumiere Viewer"; Filename: "{uninstallexe}"
Name: "{userdesktop}\Lumiere Viewer"; Filename: "{app}\lumiere-native.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\lumiere-native.exe"; Parameters: "--register"; Flags: waituntilterminated runhidden
Filename: "{app}\lumiere-native.exe"; Parameters: "--set-default"; Tasks: setdefault; Flags: waituntilterminated runhidden
Filename: "{app}\lumiere-native.exe"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent unchecked

[UninstallRun]
Filename: "{app}\lumiere-native.exe"; Parameters: "--uninstall"; RunOnceId: "UnregisterLumiere"; Flags: waituntilterminated runhidden
