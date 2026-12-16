param([Parameter(Mandatory)][string]$Executable, [Parameter(Mandatory)][string]$OutputDirectory, [switch]$RequireRunning, [ValidateSet('Codex','Claude')][string]$Provider='Codex', [switch]$AllowUnavailable)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class MonitorWindow {
    public delegate bool Visitor(IntPtr h, IntPtr unused);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr root, Visitor callback, IntPtr unused);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,StringBuilder text,int len);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect rect);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [StructLayout(LayoutKind.Sequential)]
    struct MouseInput { public int x,y; public uint data,flags,time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct Input { public uint type; public MouseInput mouse; }
    [DllImport("user32.dll")] static extern uint SendInput(uint count,Input[] events,int size);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    public static void Click(Point p) {
        // Submit movement and button events together at physical virtual-desktop coordinates.
        int x=(int)(((long)(p.X-GetSystemMetrics(76))*65536+32768)/GetSystemMetrics(78));
        int y=(int)(((long)(p.Y-GetSystemMetrics(77))*65536+32768)/GetSystemMetrics(79));
        var events=new Input[]{
            new Input{mouse=new MouseInput{x=x,y=y,flags=0xc001}},
            new Input{mouse=new MouseInput{flags=2}},
            new Input{mouse=new MouseInput{flags=4}}
        };
        if(SendInput(3,events,Marshal.SizeOf(typeof(Input)))!=3) throw new InvalidOperationException("Mouse input failed");
    }
    public struct Point { public int X,Y; }
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point p);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent,IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int height,uint flags);
    public struct Rect { public int Left,Top,Right,Bottom; }
    [DllImport("user32.dll")] static extern bool EnumWindows(Visitor callback,IntPtr p);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    public static IntPtr Details(int pid) {
        IntPtr result=IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr p) {
            int id; GetWindowThreadProcessId(h,out id);
            if(id==pid && IsWindowVisible(h)) {
                var title=new StringBuilder(128); GetWindowText(h,title,128);
                if(title.ToString()=="AI Usage Monitor") {result=h;return false;}
            }
            return true;
        },IntPtr.Zero);
        return result;
    }
    public static IntPtr Widget() { return Widget("Codex"); }
    public static IntPtr Widget(string provider) {
        IntPtr found=IntPtr.Zero;
        EnumChildWindows(FindWindow("Shell_TrayWnd",null), delegate(IntPtr h, IntPtr unused) {
            var title=new StringBuilder(128); GetWindowText(h,title,128);
            if(title.ToString()==provider+" weekly usage" && IsWindowVisible(h)) {found=h;return false;}
            return true;
        },IntPtr.Zero);
        return found;
    }
}
"@
[void][MonitorWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
$exe = (Resolve-Path -LiteralPath $Executable).Path
if (!(Get-Process -Name 'ai-usage-monitor' -ErrorAction SilentlyContinue)) { if ($RequireRunning) { throw "Monitor exited" }; Start-Process -FilePath $exe }
New-Item -Path $OutputDirectory -ItemType Directory -Force | Out-Null
function Save-Window($Handle,$Name) {
    $rect = New-Object MonitorWindow+Rect
    [void][MonitorWindow]::GetWindowRect($Handle,[ref]$rect)
    $width=$rect.Right-$rect.Left
    $height=$rect.Bottom-$rect.Top
    if ($width -le 0 -or $height -le 0) { throw "Empty window: $Name" }
    $bitmap=[Drawing.Bitmap]::new($width,$height)
    $graphics=[Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($rect.Left,$rect.Top,0,0,$bitmap.Size)
        $bitmap.Save((Join-Path $OutputDirectory "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
    } finally { $graphics.Dispose(); $bitmap.Dispose() }
    Write-Output "$Name rendered at ${width}x${height}"
}
$statusPattern = if ($AllowUnavailable) { '\d+%|claude auth login' } else { '\d+%' }
$deadline=(Get-Date).AddSeconds(60)
do {
    $widget=[MonitorWindow]::Widget($Provider)
    if ($widget -ne [IntPtr]::Zero) {
        $root=[Windows.Automation.AutomationElement]::FromHandle($widget)
        $condition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button)
        $button=$root.FindAll([Windows.Automation.TreeScope]::Descendants,$condition) | Where-Object { $_.Current.Name -match $statusPattern } | Select-Object -First 1
        if ($button -and $button.Current.Name -match $statusPattern) { break }
    }
    Start-Sleep -Milliseconds 500
} while ((Get-Date) -lt $deadline)
if ($widget -eq [IntPtr]::Zero) { throw 'Visible taskbar descendant missing' }
$instance = Get-Process -Name 'ai-usage-monitor' | Where-Object Path -eq $exe | Select-Object -First 1
if (!$instance) { throw 'Requested executable is not running' }
$opened=[MonitorWindow]::Details($instance.Id)
if ($opened -ne [IntPtr]::Zero) {
    [void][MonitorWindow]::PostMessage($opened,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Milliseconds 500
}
Save-Window $widget widget
if (!$button -or $button.Current.Name -notmatch $statusPattern) { throw 'Live quota button missing' }
Write-Output $button.Current.Name
$rect = New-Object MonitorWindow+Rect
[void][MonitorWindow]::GetWindowRect($widget,[ref]$rect)
$prior = New-Object MonitorWindow+Point
[void][MonitorWindow]::GetCursorPos([ref]$prior)
$point = New-Object MonitorWindow+Point
$point.X = [int](($rect.Left + $rect.Right)/2)
$point.Y = [int](($rect.Top + $rect.Bottom)/2)
$hit = [MonitorWindow]::WindowFromPoint($point)
if ($hit -ne $widget -and ![MonitorWindow]::IsChild($widget,$hit)) { throw "Ring is covered at $($point.X),$($point.Y) by HWND $hit" }
try {
    [MonitorWindow]::Click($point)
    Start-Sleep -Milliseconds 500
} finally { [void][MonitorWindow]::SetCursorPos($prior.X,$prior.Y) }
$deadline=(Get-Date).AddSeconds(10)
do {
    $popup=[MonitorWindow]::Details($instance.Id)
    if ($popup -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 100
} while ((Get-Date) -lt $deadline)
Start-Sleep -Milliseconds 400
if ($popup -eq [IntPtr]::Zero -or ![MonitorWindow]::IsWindowVisible($popup)) { throw 'Details popup missing' }
$panelRoot=[Windows.Automation.AutomationElement]::FromHandle($popup)
$serviceName=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$Provider)
if (!$panelRoot.FindFirst([Windows.Automation.TreeScope]::Descendants,$serviceName)) { throw "Wrong provider in details panel: $Provider" }
Save-Window $popup details
