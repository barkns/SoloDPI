#ifndef AppVersion
  #define AppVersion "0.4.0"
#endif
#ifndef DistDir
  #define DistDir "..\dist"
#endif

[Setup]
AppId={{8F4B2C91-4E3A-4B18-9D72-5A6C3F1E8B04}
AppName=SoloDPI
AppVersion={#AppVersion}
AppVerName=SoloDPI {#AppVersion}
AppPublisher=Barkın Aslan
AppPublisherURL=https://github.com/barkns/SoloDPI
AppSupportURL=https://github.com/barkns/SoloDPI/issues
AppUpdatesURL=https://github.com/barkns/SoloDPI/releases
DefaultDirName={autopf}\SoloDPI
DefaultGroupName=SoloDPI
DisableProgramGroupPage=yes
DisableDirPage=no
AllowNoIcons=yes
LicenseFile=..\LICENSE
OutputDir={#DistDir}
OutputBaseFilename=SoloDPI-v{#AppVersion}-Setup
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\SoloDPI.exe
UninstallDisplayName=SoloDPI
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern dark
WizardImageFile=wizard_side.png
WizardImageFileDynamicDark=wizard_side.png
WizardSmallImageFile=wizard_small.png
WizardSmallImageFileDynamicDark=wizard_small.png
WizardImageStretch=yes
ShowLanguageDialog=auto
AppMutex=Local\SoloDPI_SingleInstance_v1
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName=SoloDPI
VersionInfoDescription=SoloDPI Setup

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
turkish.AutoStartTask=Windows açıldığında sistem tepsisinde sessiz başlat
english.AutoStartTask=Start silently in the system tray when Windows starts

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "{cm:AutoStartTask}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#DistDir}\SoloDPI.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#DistDir}\WinDivert.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#DistDir}\WinDivert64.sys"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SoloDPI"; Filename: "{app}\SoloDPI.exe"
Name: "{group}\{cm:UninstallProgram,SoloDPI}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\SoloDPI"; Filename: "{app}\SoloDPI.exe"; Tasks: desktopicon

[Run]
Filename: "{sys}\schtasks.exe"; Parameters: "/Create /TN ""SoloDPI"" /TR ""\""{app}\SoloDPI.exe\"" --silent"" /SC ONLOGON /RL HIGHEST /F"; Tasks: autostart; Flags: runhidden
Filename: "{app}\SoloDPI.exe"; Description: "{cm:LaunchProgram,SoloDPI}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM SoloDPI.exe"; Flags: runhidden; RunOnceId: "StopSoloDPI"
Filename: "{sys}\schtasks.exe"; Parameters: "/Delete /TN ""SoloDPI"" /F"; Flags: runhidden; RunOnceId: "RemoveAutostart"