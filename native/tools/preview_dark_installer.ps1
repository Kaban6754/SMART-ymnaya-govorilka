param([Parameter(Mandatory)][string]$Setup,[Parameter(Mandatory)][ValidateSet('russian','english')][string]$Language,[Parameter(Mandatory)][string]$Output)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') {throw 'Disposable Windows QA only'}
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Collections.Generic;
public static class SetupPreview {
    [StructLayout(LayoutKind.Sequential)] public struct RECT {public int Left,Top,Right,Bottom;}
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder s,int n);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc,IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr hwnd,EnumProc proc,IntPtr lParam);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hwnd,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] static extern IntPtr SendText(IntPtr hwnd,uint msg,IntPtr w,StringBuilder l);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
    delegate bool EnumProc(IntPtr hwnd,IntPtr lParam);
    public static string Text(IntPtr hwnd) {var s=new StringBuilder(512);GetWindowText(hwnd,s,s.Capacity);return s.ToString();}
    public static string Class(IntPtr hwnd){var s=new StringBuilder(128);GetClassName(hwnd,s,s.Capacity);return s.ToString();}
    public static IntPtr FindWizard() {
        IntPtr found=FindWindow("TWizardForm",null);
        if(found!=IntPtr.Zero && IsWindowVisible(found) && Text(found).IndexOf("SMART",StringComparison.OrdinalIgnoreCase)>=0) return found;
        found=IntPtr.Zero;
        EnumWindows((h,p)=>{var text=Text(h);var cls=Class(h);if(IsWindowVisible(h)&&text.IndexOf("SMART",StringComparison.OrdinalIgnoreCase)>=0&&cls.IndexOf("Wizard",StringComparison.OrdinalIgnoreCase)>=0){found=h;return false;}return true;},IntPtr.Zero);
        return found;
    }
    public static string DescribeInstallerWindows() {
        var list=new List<string>();
        EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);var n=Text(h);var c=Class(h);if(IsWindowVisible(h)&&(n.IndexOf("SMART",StringComparison.OrdinalIgnoreCase)>=0||c.IndexOf("Wizard",StringComparison.OrdinalIgnoreCase)>=0||c.IndexOf("Setup",StringComparison.OrdinalIgnoreCase)>=0))list.Add(id+" "+c+" "+n);return true;},IntPtr.Zero);
        return string.Join(" | ",list);
    }
    public static IntPtr Button(IntPtr root,string word) {
        IntPtr found=IntPtr.Zero;
        EnumChildWindows(root,(h,p)=>{var s=new StringBuilder(128);GetClassName(h,s,s.Capacity);var txt=new StringBuilder(512);SendText(h,0x000D,(IntPtr)txt.Capacity,txt);var n=txt.ToString().Replace("&","");
            if(IsWindowVisible(h)&&s.ToString().Contains("Button")&&n.Contains(word)){found=h;return false;} return true;},IntPtr.Zero);
        return found;
    }
}
'@
New-Item -ItemType Directory -Force $Output | Out-Null
$previewDest=Join-Path $env:RUNNER_TEMP 'smart-preview-never-install'
$previewLog=Join-Path $env:RUNNER_TEMP "smart-dark-preview-$Language.log"
$p=Start-Process -FilePath $Setup -ArgumentList "/LANG=$Language /DIR=`"$previewDest`" /NORESTART /LOG=`"$previewLog`"" -PassThru
$hwnd=[IntPtr]::Zero
[uint32]$windowPid=0
function Capture([IntPtr]$h,[string]$file) {
    # Wait until Inno's final placement/title/paint is complete before reading its rectangle.
    [SetupPreview]::SetForegroundWindow($h)|Out-Null
    Start-Sleep -Milliseconds 1400
    $rect=New-Object SetupPreview+RECT
    if(![SetupPreview]::GetWindowRect($h,[ref]$rect)){throw 'Installer rectangle unavailable'}
    Start-Sleep -Milliseconds 400
    if(![SetupPreview]::GetWindowRect($h,[ref]$rect)){throw 'Installer rectangle not stable'}
    $width=$rect.Right-$rect.Left; $height=$rect.Bottom-$rect.Top
    if($width -lt 400 -or $height -lt 250){throw "Unexpected installer dimensions: ${width}x${height}"}
    $bmp=[System.Drawing.Bitmap]::new($width,$height)
    $g=[System.Drawing.Graphics]::FromImage($bmp)
    try{
        if([SetupPreview]::GetForegroundWindow() -eq $h){
            $g.CopyFromScreen($rect.Left,$rect.Top,0,0,$bmp.Size)
        }else{
            $dc=$g.GetHdc(); try{if(![SetupPreview]::PrintWindow($h,$dc,2)){throw 'Window capture failed'}}finally{$g.ReleaseHdc($dc)}
        }
        $dark=0;$mint=0;$count=0
        for($y=10;$y -lt $height-10;$y+=5){for($x=10;$x -lt $width-10;$x+=5){
            $c=$bmp.GetPixel($x,$y);$count++
            if((($c.R+$c.G+$c.B)/3)-lt 112){$dark++}
            if($c.G -gt 140 -and $c.G -gt ($c.R+15) -and $c.B -gt 100){$mint++}
        }}
        $ratio=$dark/[double]$count
        $bmp.Save($file,[System.Drawing.Imaging.ImageFormat]::Png)
        Write-Host "Actual installer screenshot $([IO.Path]::GetFileName($file)): ${width}x${height}; dark ratio=$ratio; mint samples=$mint"
        if($ratio -lt 0.65){throw 'Installer screenshot does not appear dark'}
        if($mint -lt 4){throw 'Installer screenshot missing the custom mint artwork'}
    }finally{$g.Dispose();$bmp.Dispose()}
}
try {
    for($i=0;$i -lt 150;$i++){
        $hwnd=[SetupPreview]::FindWizard()
        if($hwnd -ne [IntPtr]::Zero){break}
        if($p.HasExited){throw "Installer exited early: $($p.ExitCode)"}
        Start-Sleep -Milliseconds 200
    }
    if($hwnd -eq [IntPtr]::Zero){Write-Host ([SetupPreview]::DescribeInstallerWindows()); if(Test-Path $previewLog){Get-Content $previewLog -Tail 30}; throw 'Installer wizard not found'}
    [SetupPreview]::GetWindowThreadProcessId($hwnd,[ref]$windowPid)|Out-Null
    $owner=Get-Process -Id $windowPid -ErrorAction Stop
    $prefix=[IO.Path]::GetFileNameWithoutExtension($Setup)
    Write-Host "Wizard class=$([SetupPreview]::Class($hwnd)); title=$([SetupPreview]::Text($hwnd)); process=$($owner.ProcessName)"
    if($windowPid -ne $p.Id -and !$owner.ProcessName.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){
        $windowPid=0; throw 'Wizard does not belong to the test setup'
    }
    Capture $hwnd (Join-Path $Output "$Language-welcome.png")
    $next=if($Language -eq 'russian'){'Далее'}else{'Next'}
    $button=[SetupPreview]::Button($hwnd,$next)
    if($button -eq [IntPtr]::Zero){throw "Next button not found: $next"}
    [SetupPreview]::SendMessage($button,0xF5,[IntPtr]::Zero,[IntPtr]::Zero)|Out-Null
    Start-Sleep -Milliseconds 500
    Capture $hwnd (Join-Path $Output "$Language-folder.png")
} finally {
    # Never click Install in the preview. Shut down only the test-owned setup processes.
    if($windowPid -ne 0){Stop-Process -Id $windowPid -Force -ErrorAction SilentlyContinue}
    if(!$p.HasExited){Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue}
    Start-Sleep -Seconds 1
}
if(Test-Path -LiteralPath (Join-Path $previewDest 'SMART.exe')){throw 'Preview unexpectedly installed app'}
