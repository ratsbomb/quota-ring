param([Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class ShellThemeTest {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls,string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out int pid);
    public static int ExplorerPid() {
        int pid; GetWindowThreadProcessId(FindWindow("Shell_TrayWnd",null),out pid); return pid;
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr hwnd,uint msg,UIntPtr wp,string lp,uint flags,uint timeout,out UIntPtr result);
}
"@
$registry='HKCU:/Software/Microsoft/Windows/CurrentVersion/Themes/Personalize'
$original=@{}
function Broadcast-Theme {
    $result=[UIntPtr]::Zero
    [void][ShellThemeTest]::SendMessageTimeout([IntPtr]65535,0x1a,[UIntPtr]::Zero,'ImmersiveColorSet',2,150,[ref]$result)
    Start-Sleep -Seconds 2
}
function Close-Details($instance) {
    $h=[MonitorWindow]::Details($instance.Id)
    if($h -ne [IntPtr]::Zero) { [void][MonitorWindow]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero) }
}
$app=Get-Process ai-usage-monitor -ErrorAction Stop | Select-Object -First 1
try {
    foreach ($key in 'AppsUseLightTheme','SystemUsesLightTheme') {
        $original[$key]=Get-ItemPropertyValue $registry $key -ErrorAction SilentlyContinue
        New-ItemProperty $registry -Name $key -PropertyType DWord -Value 1 -Force | Out-Null
    }
    Broadcast-Theme
    & "$PSScriptRoot/check-taskbar.ps1" -Executable $app.Path -RequireRunning -OutputDirectory (Join-Path $OutputDirectory before)
    $oldWidget=[MonitorWindow]::Widget()
    Close-Details $app
    $oldExplorer=[ShellThemeTest]::ExplorerPid()
    $shell=Get-Process -Id $oldExplorer
    if ($shell.ProcessName -ne 'explorer' -or $shell.SessionId -ne $app.SessionId) { throw 'Unexpected taskbar owner' }
    Stop-Process -Id $oldExplorer
    $deadline=(Get-Date).AddSeconds(12)
    do { Start-Sleep -Milliseconds 300; $newExplorer=[ShellThemeTest]::ExplorerPid() } while (($newExplorer -eq 0 -or $oldExplorer -eq $newExplorer) -and (Get-Date) -lt $deadline)
    if (!$newExplorer) { Start-Process explorer.exe; Start-Sleep -Seconds 4 }
    $newExplorer=[ShellThemeTest]::ExplorerPid()
    if (!$newExplorer -or $oldExplorer -eq $newExplorer) { throw 'Explorer restart failed' }
    & "$PSScriptRoot/check-taskbar.ps1" -Executable $app.Path -RequireRunning -OutputDirectory (Join-Path $OutputDirectory after)
    $newWidget=[MonitorWindow]::Widget()
    if ($app.HasExited -or $newWidget -eq $oldWidget) { throw 'Widget recreation failed' }
    Write-Output "Explorer $oldExplorer -> $newExplorer, widget $oldWidget -> $newWidget, monitor PID $($app.Id)"
    Close-Details $app
} finally {
    foreach ($key in $original.Keys) {
        if ($null -eq $original[$key]) { Remove-ItemProperty $registry -Name $key -ErrorAction SilentlyContinue }
        else { Set-ItemProperty $registry -Name $key -Value $original[$key] }
    }
    Broadcast-Theme
}
