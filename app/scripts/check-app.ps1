# Checks the built tray app the way a user would use it: the icon, its menu, the
# window, closing it, starting the app again, and Quit. While the window is open it also watches for
# network connections, which there must be none of (docs/decisions/0007, 0011).
#
# Run it with `npm run check` after `npm run tauri build`. It takes about half a
# minute, and only touches windows and processes of the copy it starts. Like any
# copy, that one cleans a picture it finds on the clipboard.

param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\..\target\release\snipscrub-app.exe'),
    # How long to watch for connections.
    [int]$Seconds = 20
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Native {
    delegate bool EnumProc(IntPtr window, IntPtr extra);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct IconId { public uint Size; public IntPtr Window; public uint Id; public Guid Guid; }
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr extra);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr menu, uint item, StringBuilder text, int size, uint flags);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr result);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref IconId id, out Rect rect);

    // A process's visible windows, or all of them, as "handle|class|title".
    public static string[] Windows(uint process, bool hidden) {
        var found = new List<string>();
        EnumWindows((window, extra) => {
            uint owner; GetWindowThreadProcessId(window, out owner);
            if (owner == process && (hidden || IsWindowVisible(window))) {
                var name = new StringBuilder(256); GetClassName(window, name, 256);
                var title = new StringBuilder(256); GetWindowText(window, title, 256);
                found.Add(window + "|" + name + "|" + title);
            }
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }

    // Whether the taskbar has an icon with this id.
    public static bool HasIcon(IntPtr window, uint id) {
        var icon = new IconId { Window = window, Id = id };
        icon.Size = (uint)Marshal.SizeOf(icon);
        Rect rect;
        return Shell_NotifyIconGetRect(ref icon, out rect) == 0;
    }

    public static string[] MenuItems(IntPtr menuWindow) {
        IntPtr menu; SendMessageTimeout(menuWindow, 0x01E1 /* MN_GETHMENU */, IntPtr.Zero, IntPtr.Zero, 2, 2000, out menu);
        var items = new List<string>();
        for (uint i = 0; i < GetMenuItemCount(menu); i++) {
            var text = new StringBuilder(256);
            GetMenuString(menu, i, text, 256, 0x400 /* by position */);
            if (text.Length > 0) items.Add(text.ToString());
        }
        return items.ToArray();
    }
}
'@

$script:failures = 0
function Assert-That($passed, $what) {
    if (-not $passed) { $script:failures++ }
    '{0}  {1}' -f $(if ($passed) { 'ok  ' } else { 'FAIL' }), $what
}
function Wait-Until([scriptblock]$test, $seconds = 10) {
    $end = (Get-Date).AddSeconds($seconds)
    do {
        $value = & $test
        if ($value) { return $value }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $end)
}
function Get-Windows([switch]$Hidden) {
    [Native]::Windows($app.Id, $Hidden) | ForEach-Object {
        $handle, $class, $title = $_ -split '\|', 3
        [pscustomobject]@{ Handle = [IntPtr][long]$handle; Class = $class; Title = $title }
    }
}
function Get-AppWindow { Get-Windows | Where-Object { $_.Title -eq 'SnipScrub' } }
function Get-MenuWindow { Get-Windows | Where-Object { $_.Class -eq '#32768' } | Select-Object -First 1 }

# What the taskbar sends the icon's own hidden window for a click. The class and
# the message are the tray-icon crate's.
function Send-IconClick($mouseMessage) {
    [void][Native]::PostMessage($tray.Handle, 6002, [IntPtr]$iconId, [IntPtr]$mouseMessage)
}
function Send-Key($window, $key) {
    [void][Native]::PostMessage($window.Handle, 0x0100 <# WM_KEYDOWN #>, [IntPtr]$key, [IntPtr]0)
    Start-Sleep -Milliseconds 120
}
# Right-clicks the icon, steps down to an item with the arrow key, and presses Enter.
function Select-MenuItem($name) {
    Send-IconClick 0x0205
    $menu = Wait-Until { Get-MenuWindow } 5
    if (-not $menu) { return $false }
    $at = [Array]::IndexOf([Native]::MenuItems($menu.Handle), $name)
    for ($i = 0; $i -le $at; $i++) { Send-Key $menu 0x28 }
    Send-Key $menu $(if ($at -ge 0) { 0x0D } else { 0x1B })
    return $at -ge 0
}
# The web view's processes name the program they belong to.
function Get-WebViewProcesses {
    Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
        Where-Object { $_.CommandLine -and $_.CommandLine.Contains($webViewFolder) }
}

if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Exe)) -ErrorAction SilentlyContinue) {
    'Quit SnipScrub first: only one copy runs at a time.'
    exit 1
}
$app = Start-Process -FilePath $Exe -PassThru
$null = $app.Handle # keeps the exit code readable
$webViewFolder = Join-Path $env:LOCALAPPDATA 'io.github.mian-m-jahanzaib.snipscrub'
try {
    $tray = Wait-Until { Get-Windows -Hidden | Where-Object { $_.Class -eq 'tray_icon_app' } }
    $iconId = Wait-Until { 1..5 | Where-Object { [Native]::HasIcon($tray.Handle, $_) } | Select-Object -First 1 }
    Assert-That $iconId 'the icon is in the notification area'
    Assert-That (-not (Get-AppWindow)) 'it starts with no window'

    Assert-That (Select-MenuItem 'Open SnipScrub') 'the menu has Open SnipScrub'
    $window = Wait-Until { Get-AppWindow } 20
    Assert-That $window 'it opens the window'
    $text = Wait-Until {
        $root = [Windows.Automation.AutomationElement]::FromHandle($window.Handle)
        $root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) |
            # It depends on what's on the clipboard.
            Where-Object { $_.Current.Name -match '^Nothing |^Checking |^Couldn''t check |^Hide | hidden$' }
    } 20
    Assert-That $text 'the window shows its page'

    $connections = @{}
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) {
        $ids = @($app.Id) + @(Get-WebViewProcesses | ForEach-Object { [int]$_.ProcessId })
        Get-NetTCPConnection -ErrorAction SilentlyContinue |
            Where-Object { $ids -contains $_.OwningProcess -and $_.RemoteAddress -notin '0.0.0.0', '::' } |
            ForEach-Object { $connections["$($_.RemoteAddress):$($_.RemotePort)"] = $true }
        Start-Sleep -Milliseconds 200
    }
    Assert-That ($connections.Count -eq 0) "no network connections in $Seconds seconds $($connections.Keys -join ', ')"

    [void](Select-MenuItem 'Open SnipScrub')
    Start-Sleep -Milliseconds 500
    Assert-That (@(Get-AppWindow).Count -eq 1) 'opening it again shows the same window'
    [void][Native]::PostMessage($window.Handle, 0x0010 <# WM_CLOSE #>, [IntPtr]0, [IntPtr]0)
    Assert-That (Wait-Until { -not (Get-AppWindow) -and -not (Get-WebViewProcesses) }) 'closing it ends the web view'
    Assert-That (-not $app.HasExited -and [Native]::HasIcon($tray.Handle, $iconId)) 'the app stays in the tray'

    $another = Start-Process -FilePath $Exe -PassThru
    $null = $another.Handle
    Assert-That ($another.WaitForExit(10000) -and $another.ExitCode -eq 0) 'another copy ends by itself'
    $window = Wait-Until { Get-AppWindow } 20
    Assert-That $window 'and the first opens its window'
    [void][Native]::PostMessage($window.Handle, 0x0010, [IntPtr]0, [IntPtr]0)
    Assert-That (Wait-Until { -not (Get-AppWindow) }) 'which closes'

    Send-IconClick 0x0202
    Assert-That (Wait-Until { Get-AppWindow } 20) 'a left-click opens the window'
    Assert-That (Select-MenuItem 'Quit') 'the menu has Quit'
    Assert-That ($app.WaitForExit(10000) -and $app.ExitCode -eq 0) 'Quit ends the app'
    Assert-That (-not [Native]::HasIcon($tray.Handle, $iconId)) 'and removes the icon'
} finally {
    if (-not $app.HasExited) { $app.Kill() }
}
if ($script:failures) { "$script:failures failed"; exit 1 }
'all good'
