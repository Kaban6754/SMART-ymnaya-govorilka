$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows' -or $env:SMART_VM_QA -ne '1') { throw 'Only run in the disposable Windows QA job.' }
Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber
Get-CimInstance Win32_ComputerSystem | Select-Object Manufacturer, Model
# Evaluation only, no redistribution. https://vb-audio.com/Services/licensing.htm
$driverZip=Join-Path $env:RUNNER_TEMP 'VBCABLE_Driver_Pack46.zip'
Invoke-WebRequest -UseBasicParsing -Uri 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip' -OutFile $driverZip
if ((Get-FileHash $driverZip -Algorithm SHA256).Hash.ToLowerInvariant() -ne 'bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90') {throw 'VB-CABLE archive changed; inspect it before running'}
$driver=Join-Path $env:RUNNER_TEMP 'vb-audio-qa'
Expand-Archive -LiteralPath $driverZip -DestinationPath $driver
$cat=Join-Path $driver 'vbaudio_cable64_win10.cat'
$sig=Get-AuthenticodeSignature -FilePath $cat
$sig | Format-List Status,StatusMessage,SignerCertificate
if ($sig.Status -ne 'Valid') {throw 'Driver catalog signature is not valid'}
$inf=Join-Path $driver 'vbMmeCable64_win10.inf'
# Use supported SetupAPI to register the root device; pnputil installs signed driver.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.ComponentModel;
public static class RootAudioDevice {
    [StructLayout(LayoutKind.Sequential)] struct SP_DEVINFO_DATA { public uint cbSize; public Guid ClassGuid; public uint DevInst; public UIntPtr Reserved; }
    [DllImport("setupapi.dll", SetLastError=true)] static extern IntPtr SetupDiCreateDeviceInfoList(ref Guid g, IntPtr parent);
    [DllImport("setupapi.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool SetupDiCreateDeviceInfo(IntPtr set, string name, ref Guid g, string desc, IntPtr parent, uint flags, ref SP_DEVINFO_DATA data);
    [DllImport("setupapi.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool SetupDiSetDeviceRegistryProperty(IntPtr set, ref SP_DEVINFO_DATA data, uint prop, byte[] value, uint size);
    [DllImport("setupapi.dll", SetLastError=true)] static extern bool SetupDiCallClassInstaller(uint fn, IntPtr set, ref SP_DEVINFO_DATA data);
    [DllImport("setupapi.dll", SetLastError=true)] static extern bool SetupDiDestroyDeviceInfoList(IntPtr set);
    public static void Register() {
        Guid g=new Guid("4d36e96c-e325-11ce-bfc1-08002be10318");
        IntPtr set=SetupDiCreateDeviceInfoList(ref g,IntPtr.Zero);
        if(set==new IntPtr(-1)) throw new Win32Exception();
        try {
            SP_DEVINFO_DATA data=new SP_DEVINFO_DATA(); data.cbSize=(uint)Marshal.SizeOf(data);
            if(!SetupDiCreateDeviceInfo(set,"MEDIA",ref g,null,IntPtr.Zero,1,ref data)) throw new Win32Exception();
            byte[] hw=System.Text.Encoding.Unicode.GetBytes("VBAudioVACWDM\0\0");
            if(!SetupDiSetDeviceRegistryProperty(set,ref data,1,hw,(uint)hw.Length)) throw new Win32Exception();
            if(!SetupDiCallClassInstaller(0x19,set,ref data)) throw new Win32Exception();
        } finally {SetupDiDestroyDeviceInfoList(set);}
    }
}
'@
& pnputil.exe /add-driver $inf
if ($LASTEXITCODE -ne 0) {throw "Drive stage failed: $LASTEXITCODE"}
[RootAudioDevice]::Register()
& pnputil.exe /add-driver $inf /install
if ($LASTEXITCODE -ne 0) {throw "Driver installation failed/reboot required: $LASTEXITCODE"}
& pnputil.exe /scan-devices
foreach ($svc in @('AudioEndpointBuilder','Audiosrv')) {
  Set-Service -Name $svc -StartupType Manual
  Start-Service -Name $svc
}
Start-Sleep -Seconds 5
Get-PnpDevice -Class Media,AudioEndpoint | Select-Object Status,Class,FriendlyName,Problem | Format-Table -AutoSize
if (!(Get-PnpDevice -Class AudioEndpoint -PresentOnly | Where-Object {$_.Status -eq 'OK' -and $_.FriendlyName -match 'CABLE Output'})) {throw 'No working capture endpoint: driver may require restart or unsupported in this VM.'}
# The disposable machine has no physical microphone or personal data; only the test cable.
# Inspect OS policy, and honor any managed denial (do not change group policies).
$policy='HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
$mp=Get-ItemProperty $policy -ErrorAction SilentlyContinue
$mp | Select-Object LetAppsAccessMicrophone,LetDesktopAppsAccessMicrophone,LetDesktopAppsAccessMicrophone_ForceDenyTheseApps,LetDesktopAppsAccessMicrophone_RequireSignedApps | Format-List
if ($mp.LetAppsAccessMicrophone -eq 2 -or $mp.LetDesktopAppsAccessMicrophone -eq 2) {throw 'Managed microphone deny policy; cannot use virtual microphone on this host'}
# Enable normal microphone privacy consent in the ephemeral test account ONLY if disabled.
foreach($path in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone','HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged','HKLM:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone')) {
  $consent=(Get-ItemProperty -LiteralPath $path -ErrorAction SilentlyContinue).Value
  Write-Host "Virtual mic consent $path = $consent"
  if(($consent -eq 'Deny' -or [string]::IsNullOrEmpty($consent)) -and $path.StartsWith('HKCU:')) {
    New-Item -Path $path -Force | Out-Null
    New-ItemProperty -LiteralPath $path -Name 'Value' -Value 'Allow' -PropertyType String -Force | Out-Null
    Write-Host 'Granted local virtual microphone consent in this disposable user account.'
  }
}
# Driver setup docs recommend restart; try normal audio service reinitialization
# rather than rebooting the ephemeral runner or changing any security settings.
Get-Service Audiosrv,AudioEndpointBuilder | Select-Object Name,Status,StartType
Stop-Service Audiosrv -Force
Restart-Service AudioEndpointBuilder -Force
Start-Service Audiosrv
Start-Sleep -Seconds 4
Get-Service Audiosrv,AudioEndpointBuilder | Select-Object Name,Status,StartType
