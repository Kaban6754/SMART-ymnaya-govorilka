#ifndef StageDir
  #error StageDir required (set by package.ps1)
#endif
#ifndef OutputDir
  #error OutputDir required (set by package.ps1)
#endif
#ifndef AppVersion
  #define AppVersion "1.5.0.1"
#endif

[Setup]
; Purposefully distinct from the original Python edition. Existing legacy
; files and settings are never migrated, overwritten or removed by this setup.
AppId={{23F788AD-CF93-42C5-929D-1C970CDDA442}
AppName=SMART ymnaya govorilka (Rust)
AppVersion={#AppVersion}
AppVerName=SMART ymnaya govorilka (Rust) {#AppVersion}
UninstallDisplayName=SMART ymnaya govorilka (Rust) {#AppVersion}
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
; Native fully dark Windows wizard, preserving accessibility/high-contrast.
WizardStyle=modern dark includetitlebar hidebevels
DisableWelcomePage=no
WizardImageFile=branding\wizard-panel.png
WizardSmallImageFile=branding\wizard-mark.png
WizardImageBackColor=$0018130F
WizardSmallImageBackColor=$0018130F
VersionInfoVersion={#AppVersion}
VersionInfoDescription=SMART ymnaya govorilka Rust 1.5 installer
; Bundles three verified default TinyASR model files; no Whisper weights or auto-run.
; Inno only uninstalls files installed by this script: downloaded models,
; configuration and other personal data are left intact. Bundled official model
; assets are retained on uninstall; only these three named files are updated.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
english.WelcomeLabel1=Welcome to SMART 1.5
english.WelcomeLabel2=Your voice. Your words.%n%nSMART uses local speech recognition on your computer. The verified TinyASR models are included. Click Next to choose an installation folder.
russian.WelcomeLabel1=Добро пожаловать в SMART 1.5
russian.WelcomeLabel2=Твой голос. Твой текст.%n%nSMART распознаёт речь прямо на твоём компьютере. Модели TinyASR уже в комплекте. Нажми «Далее», чтобы выбрать папку установки.
english.FinishedHeadingLabel=SMART is ready
russian.FinishedHeadingLabel=SMART готов к работе

[CustomMessages]
english.LegacyFolder=Choose a different folder: this contains the legacy Python edition.
russian.LegacyFolder=Выберите другую папку: в этой находится предыдущая Python-версия.
english.ModelSetup=Install speech models
russian.ModelSetup=Установить модели распознавания

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Excludes: "models\*"; Flags: ignoreversion recursesubdirs createallsubdirs
; Replace only these three verified official assets, including a corrupted
; previous copy. Preserve any other user models and do not uninstall weights.
Source: "{#StageDir}\models\en-ru-uk.tzf"; DestDir: "{app}\models"; Flags: ignoreversion uninsneveruninstall
Source: "{#StageDir}\models\silero_vad.onnx"; DestDir: "{app}\models"; Flags: ignoreversion uninsneveruninstall
Source: "{#StageDir}\models\tinylid.bin"; DestDir: "{app}\models"; Flags: ignoreversion uninsneveruninstall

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
