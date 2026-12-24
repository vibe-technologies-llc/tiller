[Setup]
AppId=tiller
AppName=tiller
AppVersion={#AppVersion}
AppVerName=tiller {#AppVersion}
AppPublisher=tiller
DefaultDirName={autopf}\tiller
UsePreviousAppDir=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
SetupArchitecture=x64
CloseApplications=yes
CloseApplicationsFilter=*.exe
RestartApplications=no
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\tiller.exe
UninstallDisplayName=tiller
VersionInfoDescription=tiller installer
VersionInfoProductName=tiller
VersionInfoVersion={#NumericVersion}
OutputDir={#OutputDir}
OutputBaseFilename=tiller-{#AppVersion}-x86_64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
ApplicationsFound=tiller is currently running and must be closed before Setup can update it.%n%nChoose whether Setup should close it for you, or close it yourself before continuing.
ApplicationsFound2=tiller is currently running and must be closed before Setup can continue. Close it from its tray icon or window, then try again.

[Files]
Source: "{#Binary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}\licences"; Flags: ignoreversion
Source: "..\..\assets\fonts\*-LICENSE.txt"; DestDir: "{app}\licences"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\tiller"; Filename: "{app}\tiller.exe"; Comment: "Controls Klipper printers"; AppUserModelID: "tiller"

[Run]
Filename: "{app}\tiller.exe"; Description: "Open tiller"; Flags: nowait postinstall skipifsilent
