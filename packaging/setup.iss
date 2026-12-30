; VoiceType — Inno Setup 6 Windows Installer Script
; Features:
;  - Folder selection (no admin required by default)
;  - Auto-detection of NVIDIA GPU + user choice: NVIDIA GPU (CUDA) vs CPU
;  - Desktop shortcut & Windows Startup options
;  - Full clean uninstaller (removes models, CUDA libs, config, logs, shortcuts)

#define MyAppName "SMART ymnaya govorilka"
#define MyAppVersion "1.2.2"
#define MyAppPublisher "SMART ymnaya govorilka (based on Fobrog/VoiceType)"
#define MyAppExeName "SMARTYmnayaGovorilka.exe"

[Setup]
AppId={{6076C465-EFE5-4D68-953F-51FA3E23BF85}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\setup
OutputBaseFilename=SMARTYmnayaGovorilka_Setup
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName} — голосовой ввод текста
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=yes

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Дополнительные задачи:"
Name: "autostart"; Description: "Запускать SMART ymnaya govorilka автоматически вместе с Windows"; GroupDescription: "Дополнительные задачи:"; Flags: unchecked

[Files]
Source: "..\dist\SMARTYmnayaGovorilka\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Удалить {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{userdesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{userstartup}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: autostart

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Запустить {#MyAppName} сейчас"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#MyAppExeName}"; Parameters: "--restarting"; Flags: nowait skipifnotsilent

[UninstallDelete]
Type: files; Name: "{app}\voicetype.log"
Type: files; Name: "{app}\config.json"
Type: files; Name: "{app}\config.tmp"

[Code]
var
  HardwarePage: TWizardPage;
  DetectLabel: TNewStaticText;
  RadioNvidia: TNewRadioButton;
  RadioNvidiaDesc: TNewStaticText;
  RadioCpu: TNewRadioButton;
  RadioCpuDesc: TNewStaticText;
  HasNvidiaGpu: Boolean;

function DetectNvidiaGpu(): Boolean;
var
  ResultCode: Integer;
begin
  Result := False;
  if Exec(ExpandConstant('{cmd}'), '/C nvidia-smi --query-gpu=name --format=csv,noheader >nul 2>&1', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    Result := (ResultCode = 0);
  end;
end;

procedure InitializeWizard();
var
  TopPos: Integer;
begin
  HasNvidiaGpu := DetectNvidiaGpu();

  HardwarePage := CreateCustomPage(
    wpSelectDir,
    'Режим распознавания речи',
    'Выберите, на чём будет работать нейросеть Whisper на этом компьютере.'
  );

  DetectLabel := TNewStaticText.Create(HardwarePage);
  DetectLabel.Parent := HardwarePage.Surface;
  DetectLabel.Left := 0;
  DetectLabel.Top := 0;
  DetectLabel.Width := HardwarePage.SurfaceWidth;
  DetectLabel.AutoSize := True;
  DetectLabel.WordWrap := True;
  DetectLabel.Font.Style := [fsBold];
  if HasNvidiaGpu then
    DetectLabel.Caption := 'Обнаружена видеокарта NVIDIA — рекомендуем режим GPU (быстрее и точнее).'
  else
    DetectLabel.Caption := 'Видеокарта NVIDIA не обнаружена — рекомендуем режим CPU (работает на любом ПК).';

  TopPos := DetectLabel.Top + DetectLabel.Height + 18;

  RadioNvidia := TNewRadioButton.Create(HardwarePage);
  RadioNvidia.Parent := HardwarePage.Surface;
  RadioNvidia.Left := 0;
  RadioNvidia.Top := TopPos;
  RadioNvidia.Width := HardwarePage.SurfaceWidth;
  RadioNvidia.Caption := 'Видеокарта NVIDIA (GPU CUDA) — максимальная скорость и точность';
  RadioNvidia.Font.Style := [fsBold];
  RadioNvidia.Checked := HasNvidiaGpu;

  RadioNvidiaDesc := TNewStaticText.Create(HardwarePage);
  RadioNvidiaDesc.Parent := HardwarePage.Surface;
  RadioNvidiaDesc.Left := 20;
  RadioNvidiaDesc.Top := RadioNvidia.Top + RadioNvidia.Height + 4;
  RadioNvidiaDesc.Width := HardwarePage.SurfaceWidth - 20;
  RadioNvidiaDesc.AutoSize := True;
  RadioNvidiaDesc.WordWrap := True;
  RadioNvidiaDesc.Caption := 'При первом запуске автоматически скачаются библиотеки CUDA (~1.2 ГБ) и модель large-v3-turbo (~1.5 ГБ) прямо в папку программы.';

  TopPos := RadioNvidiaDesc.Top + RadioNvidiaDesc.Height + 18;

  RadioCpu := TNewRadioButton.Create(HardwarePage);
  RadioCpu.Parent := HardwarePage.Surface;
  RadioCpu.Left := 0;
  RadioCpu.Top := TopPos;
  RadioCpu.Width := HardwarePage.SurfaceWidth;
  RadioCpu.Caption := 'AMD / Intel / CPU — автоматический выбор';
  RadioCpu.Font.Style := [fsBold];
  RadioCpu.Checked := not HasNvidiaGpu;

  RadioCpuDesc := TNewStaticText.Create(HardwarePage);
  RadioCpuDesc.Parent := HardwarePage.Surface;
  RadioCpuDesc.Left := 20;
  RadioCpuDesc.Top := RadioCpu.Top + RadioCpu.Height + 4;
  RadioCpuDesc.Width := HardwarePage.SurfaceWidth - 20;
  RadioCpuDesc.AutoSize := True;
  RadioCpuDesc.WordWrap := True;
  RadioCpuDesc.Caption := 'Vulkan на совместимой видеокарте, CPU при необходимости. При первом запуске скачивается модель small.';
end;

procedure WriteInitialConfig();
var
  CfgPath: String;
  DeviceVal, ModelVal, AutostartVal, JsonText: String;
begin
  CfgPath := ExpandConstant('{app}\config.json');
  if FileExists(CfgPath) then
    Exit;

  if RadioNvidia.Checked then
  begin
    DeviceVal := 'cuda';
    ModelVal := 'large-v3-turbo';
  end
  else
  begin
    DeviceVal := 'auto';
    ModelVal := 'small';
  end;

  if WizardIsTaskSelected('autostart') then
    AutostartVal := 'true'
  else
    AutostartVal := 'false';

  JsonText :=
    '{' + #13#10 +
    '  "hotkey": "ctrl_r",' + #13#10 +
    '  "trigger_mode": "hold",' + #13#10 +
    '  "show_floating_button": true,' + #13#10 +
    '  "floating_mode": "always",' + #13#10 +
    '  "model_size": "' + ModelVal + '",' + #13#10 +
    '  "device": "' + DeviceVal + '",' + #13#10 +
    '  "compute_type": "auto",' + #13#10 +
    '  "language": "keyboard_layout",' + #13#10 +
    '  "idle_unload_minutes": 5,' + #13#10 +
    '  "sound_effects": true,' + #13#10 +
    '  "auto_enter": false,' + #13#10 +
    '  "restore_clipboard": true,' + #13#10 +
    '  "autostart": ' + AutostartVal + ',' + #13#10 +
    '  "auto_check_updates": false' + #13#10 +
    '}' + #13#10;

  SaveStringToFile(CfgPath, JsonText, False);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    WriteInitialConfig();
  end;
end;

function InitializeUninstall(): Boolean;
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM SMARTYmnayaGovorilka.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(400);
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ModelsDir, CudaDir, VulkanDir, StartupLnk: String;
  ResultCode: Integer;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    StartupLnk := ExpandConstant('{userstartup}\{#MyAppName}.lnk');
    if FileExists(StartupLnk) then
      DeleteFile(StartupLnk);

    ModelsDir := ExpandConstant('{app}\models');
    CudaDir := ExpandConstant('{app}\cuda_libs');
    VulkanDir := ExpandConstant('{app}\vulkan_runtime');

    if MsgBox(
      'Удалить также скачанные модели Whisper и библиотеки CUDA/Vulkan (чтобы полностью освободить место на диске)?',
      mbConfirmation,
      MB_YESNO or MB_DEFBUTTON1
    ) = IDYES then
    begin
      if DirExists(ModelsDir) then
        DelTree(ModelsDir, True, True, True);
      if DirExists(CudaDir) then
        DelTree(CudaDir, True, True, True);
      if DirExists(VulkanDir) then
        DelTree(VulkanDir, True, True, True);
      RemoveDir(ExpandConstant('{app}'));
    end;
  end;
end;
