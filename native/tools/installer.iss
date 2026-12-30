#ifndef StageDir
  #error StageDir required (set by package.ps1)
#endif
#ifndef OutputDir
  #error OutputDir required (set by package.ps1)
#endif
#ifndef AppVersion
  #define AppVersion "1.4.8.9"
#endif

[Setup]
; Purposefully distinct from the original Python edition. Existing legacy
; files and settings are never migrated, overwritten or removed by this setup.
AppId={{23F788AD-CF93-42C5-929D-1C970CDDA442}
AppName=SMART ymnaya govorilka (Rust)
AppVersion={#AppVersion}
AppPublisher=Kaban6754
AppPublisherURL=https://github.com/Kaban6754/SMART-ymnaya-govorilka
AppSupportURL=https://github.com/Kaban6754/SMART-ymnaya-govorilka/issues
AppUpdatesURL=https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases
DefaultDirName={localappdata}\Programs\SMART ymnaya govorilka Rust
DefaultGroupName=SMART ymnaya govorilka (Rust)
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\SMART.ico
SetupIconFile={#StageDir}\SMART.ico
CloseApplications=no
RestartApplications=no
OutputDir={#OutputDir}
OutputBaseFilename=SMART-{#AppVersion}-rust-setup-win-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
VersionInfoVersion={#AppVersion}
VersionInfoDescription=SMART ymnaya govorilka Rust edition installer
; No bundled model files, no system changes, and no automatic execution.
; Inno only uninstalls files installed by this script: downloaded models,
; configuration and other personal data are left intact.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
english.LegacyFolder=Choose a different folder: this contains the legacy Python edition.
russian.LegacyFolder=Выберите другую папку: в этой находится предыдущая Python-версия.
english.ModelSetup=Install speech models
russian.ModelSetup=Установить модели распознавания

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\SMART ymnaya govorilka (Rust)"; Filename: "{app}\SMART.exe"; WorkingDir: "{app}"; IconFilename: "{app}\SMART.ico"
Name: "{group}\{cm:ModelSetup}"; Filename: "{app}\Install-models.cmd"; WorkingDir: "{app}"
Name: "{group}\{cm:UninstallProgram,SMART ymnaya govorilka (Rust)}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\SMART ymnaya govorilka (Rust)"; Filename: "{app}\SMART.exe"; WorkingDir: "{app}"; IconFilename: "{app}\SMART.ico"; Tasks: desktopicon


[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Target: String;
begin
  Target := AddBackslash(ExpandConstant('{app}'));
  Result := '';
  if FileExists(Target + 'SMARTYmnayaGovorilka.exe') or
     FileExists(Target + 'VoiceType.exe') or
     DirExists(Target + 'src\voicetype') then
    Result := ExpandConstant('{cm:LegacyFolder}');
end;
