param([Parameter(Mandatory)][string]$Executable, [Parameter(Mandatory)][string]$OutputDirectory, [ValidateSet('Codex','Claude')][string]$Provider='Codex')
$ErrorActionPreference = 'Stop'
# Use a blank window with its own UI thread for the outside click.
Add-Type -AssemblyName System.Windows.Forms
$runspace = [runspacefactory]::CreateRunspace()
$runspace.ApartmentState = 'STA'
$runspace.ThreadOptions = 'ReuseThread'
$runspace.Open()
$formState = [hashtable]::Synchronized(@{})
$ui = [powershell]::Create()
$ui.Runspace = $runspace
[void]$ui.AddScript({
    param($state)
    $form = [Windows.Forms.Form]::new()
    $form.Text = 'Flyout dismissal test'
    $form.StartPosition = 'CenterScreen'
    $form.TopMost = $true
    $form.Add_Shown({ $state.handle = $form.Handle })
    [Windows.Forms.Application]::Run($form)
    $form.Dispose()
}).AddArgument($formState)
$task = $ui.BeginInvoke()
try {
    $deadline = (Get-Date).AddSeconds(10)
    while (!$formState.ContainsKey('handle') -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 100 }
    if (!$formState.ContainsKey('handle')) { throw 'Outside test window missing' }
    $outsideHwnd = $formState.handle
    $app = Get-Process ai-usage-monitor | Where-Object Path -eq $Executable
    foreach ($round in 1..3) {
        foreach ($target in 'outside','ring') {
            & "$PSScriptRoot/check-taskbar.ps1" -Executable $Executable -RequireRunning -Provider $Provider -OutputDirectory $OutputDirectory
            $panel = [MonitorWindow]::Details($app.Id)
            $window = if ($target -eq 'ring') { [MonitorWindow]::Widget($Provider) } else { $outsideHwnd }
            if ($target -eq 'outside') {
                $bounds = [Windows.Forms.Screen]::FromHandle($panel).Bounds
                [void][MonitorWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
                $panelRect = [MonitorWindow+Rect]::new()
                [void][MonitorWindow]::GetWindowRect($panel,[ref]$panelRect)
                $x = if ($panelRect.Left -lt $bounds.Left+$bounds.Width/2) { $bounds.Right-250 } else { $bounds.Left+10 }
                [void][MonitorWindow]::SetWindowPos($window,[IntPtr](-1),$x,$bounds.Top+40,220,140,0x50)
                Start-Sleep -Milliseconds 150
            }
            [void][MonitorWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
            $rect = [MonitorWindow+Rect]::new()
            [void][MonitorWindow]::GetWindowRect($window,[ref]$rect)
            $point = [MonitorWindow+Point]::new()
            $point.X = ($rect.Left+$rect.Right)/2
            $point.Y = ($rect.Top+$rect.Bottom)/2
            $hit = [MonitorWindow]::WindowFromPoint($point)
            if ($hit -ne $window -and ![MonitorWindow]::IsChild($window,$hit)) { throw "Click target covered: $target hwnd=$window hit=$hit at $($point.X),$($point.Y), visible=$([MonitorWindow]::IsWindowVisible($window))" }
            $prior = [MonitorWindow+Point]::new()
            [void][MonitorWindow]::GetCursorPos([ref]$prior)
            try {
                if (![MonitorWindow]::IsWindowVisible($panel)) { throw 'Panel closed before click' }
                $watch = [MonitorWindow]::Click($point)
                do {
                    if (![MonitorWindow]::IsWindowVisible($panel)) { break }
                    Start-Sleep -Milliseconds 5
                } while ($watch.ElapsedMilliseconds -lt 1000)
                $watch.Stop()
                if ([MonitorWindow]::IsWindowVisible($panel)) { throw "$target click failed to dismiss" }
                Start-Sleep -Milliseconds 500
                if ([MonitorWindow]::Details($app.Id) -ne [IntPtr]::Zero) { throw "$target click reopened the panel" }
                Write-Output "$target click $round closed within $($watch.ElapsedMilliseconds) ms of mouse-down"
            } finally { [void][MonitorWindow]::SetCursorPos($prior.X,$prior.Y) }
        }
    }
} finally {
    if ($formState.ContainsKey('handle')) { [void][MonitorWindow]::PostMessage($formState.handle,0x10,[IntPtr]::Zero,[IntPtr]::Zero) }
    $ui.Dispose()
    $runspace.Dispose()
}
