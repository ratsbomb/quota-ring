param([Parameter(Mandatory)][string]$Executable, [Parameter(Mandatory)][string]$OutputDirectory, [switch]$RequireRunning, [ValidateSet('Codex','Claude')][string]$Provider='Codex', [switch]$AllowUnavailable, [switch]$FirstClick)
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
    [DllImport("user32.dll")] static extern bool SetPhysicalCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern bool GetPhysicalCursorPos(out Point p);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPhysicalPoint(Point p);
    static void PressAndRelease() {
        var events=new Input[]{
            new Input{mouse=new MouseInput{flags=2}},
            new Input{mouse=new MouseInput{flags=4}}
        };
        if(SendInput(2,events,Marshal.SizeOf(typeof(Input)))!=2) throw new InvalidOperationException("Mouse input failed");
    }
    static bool PointAt(Point p,IntPtr target) {
        if(!SetPhysicalCursorPos(p.X,p.Y)) throw new InvalidOperationException("Cannot position pointer");
        System.Threading.Thread.Sleep(80);
        Point actual;
        return GetPhysicalCursorPos(out actual) && WindowFromPhysicalPoint(actual)==target;
    }
    public static System.Diagnostics.Stopwatch Click(Point p) {
        var target=WindowFromPhysicalPoint(p);
        if(target==IntPtr.Zero || !PointAt(p,target)) throw new InvalidOperationException("Click target moved");
        var watch=System.Diagnostics.Stopwatch.StartNew();
        PressAndRelease();
        return watch;
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string name);
    public static bool TryClickWidget(IntPtr widget) {
        // UI Automation, screen capture and taskbar layout can all run before this check.
        // Re-read the current native button bounds at the point of input dispatch.
        var previous=SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            var button=FindWindowEx(widget,IntPtr.Zero,"Button",null);
            Rect r;
            if(button==IntPtr.Zero || !IsWindowVisible(button) || !GetWindowRect(button,out r)
                || r.Left>=r.Right || r.Top>=r.Bottom) return false;
            var p=new Point {X=r.Left+(r.Right-r.Left)/2,Y=r.Top+(r.Bottom-r.Top)/2};
            if(WindowFromPhysicalPoint(p)!=button || !PointAt(p,button)) return false;
            PressAndRelease();
            return true;
        } finally { SetThreadDpiAwarenessContext(previous); }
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
                if(title.ToString()=="Quota Ring") {result=h;return false;}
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
            if(title.ToString()==(provider=="Claude" ? "Claude five-hour usage" : "Codex weekly usage") && IsWindowVisible(h)) {found=h;return false;}
            return true;
        },IntPtr.Zero);
        return found;
    }
}
"@
[void][MonitorWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
$exe = (Resolve-Path -LiteralPath $Executable).Path
if (!(Get-Process -Name 'quota-ring' -ErrorAction SilentlyContinue)) { if ($RequireRunning) { throw "Monitor exited" }; Start-Process -FilePath $exe }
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
        if ($FirstClick) { break }
        $root=[Windows.Automation.AutomationElement]::FromHandle($widget)
        $condition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button)
        $button=$root.FindAll([Windows.Automation.TreeScope]::Descendants,$condition) | Where-Object { $_.Current.Name -match $statusPattern } | Select-Object -First 1
        if ($button -and $button.Current.Name -match $statusPattern) { break }
    }
    Start-Sleep -Milliseconds 500
} while ((Get-Date) -lt $deadline)
if ($widget -eq [IntPtr]::Zero) { throw 'Visible taskbar descendant missing' }
$instance = Get-Process -Name 'quota-ring' | Where-Object Path -eq $exe | Select-Object -First 1
if (!$instance) { throw 'Requested executable is not running' }
$opened=[MonitorWindow]::Details($instance.Id)
if ($opened -ne [IntPtr]::Zero) {
    if ($FirstClick) { throw 'Details already visible before first click' }
    [void][MonitorWindow]::PostMessage($opened,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Milliseconds 500
}
if (!$FirstClick) {
    Save-Window $widget widget
    if (!$button -or $button.Current.Name -notmatch $statusPattern) { throw 'Live quota button missing' }
    Write-Output $button.Current.Name
}
$prior = New-Object MonitorWindow+Point
[void][MonitorWindow]::GetCursorPos([ref]$prior)
try {
    $deadline=(Get-Date).AddSeconds(5)
    do {
        $widget=[MonitorWindow]::Widget($Provider)
        if ($widget -ne [IntPtr]::Zero -and [MonitorWindow]::TryClickWidget($widget)) { break }
        if ((Get-Date) -ge $deadline) { throw "Native $Provider ring is covered or unavailable" }
        Start-Sleep -Milliseconds 50
    } while ($true)
    # No click retries: wait for the panel opened by that single input.
    $deadline=(Get-Date).AddSeconds(10)
    do {
        $popup=[MonitorWindow]::Details($instance.Id)
        if ($popup -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 50
    } while ((Get-Date) -lt $deadline)
    Start-Sleep -Milliseconds 400
    if ($popup -eq [IntPtr]::Zero -or ![MonitorWindow]::IsWindowVisible($popup)) { throw 'Details popup missing after one click' }
    $panelRoot=[Windows.Automation.AutomationElement]::FromHandle($popup)
    $serviceName=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$Provider)
    $deadline=(Get-Date).AddSeconds(5)
    while (!$panelRoot.FindFirst([Windows.Automation.TreeScope]::Descendants,$serviceName)) {
        if ((Get-Date) -ge $deadline) { throw "Wrong provider in details panel: $Provider" }
        Start-Sleep -Milliseconds 50
    }
    if (![MonitorWindow]::IsWindowVisible($popup)) { throw 'Details closed while loading' }
    Save-Window $popup details
} finally { [void][MonitorWindow]::SetCursorPos($prior.X,$prior.Y) }
