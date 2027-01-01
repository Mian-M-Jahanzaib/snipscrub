# Checks the built tray app the way a user would use it: the first start, the icon,
# its menu, the window, closing it, starting the app again, and Quit. While the window is open
# it also watches for network connections, which there must be none of
# (docs/decisions/0007, 0011).
#
# Run it with `npm run check` after `npm run tauri build`. It takes about half a
# minute, and only touches windows and processes of the copy it starts. Like any
# copy, that one cleans a picture it finds on the clipboard.

param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\..\target\release\snipscrub-app.exe'),
    # How long to watch for connections.
    [int]$Seconds = 20,
    # Also does what would get in the way of somebody who works on this PC: copies
    # pictures with a password on them, saves one in the Screenshots folder for a
    # moment, takes a screenshot of everything, clicks on the notice with the mouse,
    # and has Windows start this copy for a moment. `npm run check -- -All`
    [switch]$All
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
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)] static extern string SHGetKnownFolderPath([MarshalAs(UnmanagedType.LPStruct)] Guid folder, uint flags, IntPtr token);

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

    // Windows only makes it for the first screenshot, unless somebody asks.
    public static string ScreenshotsFolder() {
        return SHGetKnownFolderPath(new Guid("b7bede81-df94-4682-a7d8-57a52620b86f"), 0x8000 /* create it */, IntPtr.Zero);
    }

    public static void Click(double x, double y) {
        SetThreadDpiAwarenessContext(new IntPtr(-4)); // counts in the screen's own pixels
        SetCursorPos((int)x, (int)y);
        mouse_event(2 /* down */, 0, 0, 0, UIntPtr.Zero);
        mouse_event(4 /* up */, 0, 0, 0, UIntPtr.Zero);
    }

    // Presses keys together.
    public static void Press(byte[] keys) {
        foreach (var key in keys) keybd_event(key, 0, 0, UIntPtr.Zero);
        Array.Reverse(keys);
        foreach (var key in keys) keybd_event(key, 0, 2 /* up */, UIntPtr.Zero);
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
function Get-Notice { Get-Windows | Where-Object { $_.Title -eq 'SnipScrub notice' } }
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
# What the page in a window has that's called like this.
function Find-Text($window, $pattern, $kind) {
    $root = [Windows.Automation.AutomationElement]::FromHandle($window.Handle)
    $root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) |
        Where-Object { $_.Current.Name -match $pattern } |
        Where-Object { -not $kind -or $_.Current.ControlType.ProgrammaticName -eq "ControlType.$kind" } |
        Select-Object -First 1
}
function Press-Button($window, $name) {
    $button = Wait-Until { Find-Text $window "^$name$" 'Button' }
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Close-Window($window) {
    [void][Native]::PostMessage($window.Handle, 0x0010 <# WM_CLOSE #>, [IntPtr]0, [IntPtr]0)
}
# The web view's processes name the program they belong to.
function Get-WebViewProcesses {
    Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
        Where-Object { $_.CommandLine -and $_.CommandLine.Contains($webViewFolder) }
}

# A picture of a made-up password, and what the app makes of it.
function New-Picture($password, $width = 640) {
    $picture = New-Object Drawing.Bitmap $width, 160
    $canvas = [Drawing.Graphics]::FromImage($picture)
    $canvas.Clear('White')
    $font = New-Object Drawing.Font 'Segoe UI', 16
    $black = [Drawing.Brushes]::Black
    $canvas.DrawString("The server is up again.`nPassword: $password", $font, $black, 20, 30)
    $picture
}
# A picture as one short text, whatever its format.
function Get-Pixels($picture) {
    if (-not $picture) { return }
    $format = [Drawing.Imaging.PixelFormat]::Format24bppRgb
    $plain = New-Object Drawing.Bitmap $picture.Width, $picture.Height, $format
    [Drawing.Graphics]::FromImage($plain).DrawImage($picture, 0, 0, $picture.Width, $picture.Height)
    $stream = New-Object IO.MemoryStream
    $plain.Save($stream, 'Bmp')
    [Convert]::ToBase64String([Security.Cryptography.SHA256]::Create().ComputeHash($stream.ToArray()))
}
function Get-Copied { Get-Pixels ([Windows.Forms.Clipboard]::GetImage()) }
# The same for a file, or nothing if it isn't there. It's only open for a moment.
function Get-Saved($file) {
    try { $content = [IO.File]::ReadAllBytes($file) } catch { return }
    Get-Pixels ([Drawing.Image]::FromStream([IO.MemoryStream]::new($content)))
}
function Click-Notice($button) {
    $found = Wait-Until { Get-Notice | ForEach-Object { Find-Text $_ "^$button$" } } 20
    $place = $found.Current.BoundingRectangle
    [Native]::Click($place.X + $place.Width / 2, $place.Y + $place.Height / 2)
}
function Test-Copying {
    $picture = New-Picture ('kettle' + '-4711-' + 'Zephyr')
    $front = [Native]::GetForegroundWindow()

    [Windows.Forms.Clipboard]::SetImage($picture)
    $text = Wait-Until { Get-Notice | ForEach-Object { Find-Text $_ '^SnipScrub hid 1 thing$' } } 20
    Assert-That $text 'a notice says that a copied password was hidden'
    $copied = Get-Copied
    Assert-That ($copied -and $copied -ne (Get-Pixels $picture)) 'the clean picture is on the clipboard'
    Assert-That ([Native]::GetForegroundWindow() -eq $front) 'the notice doesn''t take the focus'
    Click-Notice 'Undo'
    Assert-That (Wait-Until { (Get-Copied) -eq (Get-Pixels $picture) }) 'Undo brings the original back'
    Assert-That (Wait-Until { -not (Get-Notice) }) 'and closes the notice'
    Assert-That ([Native]::GetForegroundWindow() -eq $front) 'the focus is where it was'

    [Windows.Forms.Clipboard]::SetImage($picture)
    Click-Notice 'Review'
    $window = Wait-Until { Get-AppWindow } 20
    Assert-That (Wait-Until { Find-Text $window '^1 thing is hidden$' } 20) 'Review shows what was hidden'
    Assert-That (Wait-Until { -not (Get-Notice) }) 'and closes the notice'
    Assert-That ([Native]::GetForegroundWindow() -eq $window.Handle) 'the window is in front'

    [Windows.Forms.Clipboard]::SetImage((New-Picture ('walrus' + '-0815-' + 'Quartz')))
    Assert-That (-not (Wait-Until { Get-Notice } 5)) 'then a copied password brings no notice'
    Assert-That (Find-Text $window '^1 thing is hidden$') 'as the window shows it'
    Close-Window $window
    [void](Wait-Until { -not (Get-AppWindow) })
}
# The switch in the settings, and the list of what Windows starts.
function Test-Autostart {
    $list = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $listed = { (Get-ItemProperty $list -Name SnipScrub -ErrorAction SilentlyContinue).SnipScrub }
    $before = & $listed
    [void](Select-MenuItem 'Open SnipScrub')
    $window = Wait-Until { Get-AppWindow } 20
    Press-Button $window 'Settings'
    $box = Wait-Until { Find-Text $window '^Start SnipScrub' 'CheckBox' }
    $switch = $box.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
    try {
        if ($switch.Current.ToggleState -eq 'On') { $switch.Toggle() }
        Assert-That (Wait-Until { -not (& $listed) }) 'with the switch off, Windows doesn''t start it'
        $switch.Toggle()
        $command = Wait-Until { & $listed }
        Assert-That ($command -eq "`"$((Get-Item $Exe).FullName)`"") 'with the switch on, it does'
    } finally {
        if ($before) { Set-ItemProperty $list -Name SnipScrub -Value $before }
        else { Remove-ItemProperty $list -Name SnipScrub -ErrorAction SilentlyContinue }
    }
    # The way Windows does it
    $another = Start-Process -FilePath cmd.exe -ArgumentList "/s /c `"$command`"" -WindowStyle Hidden -PassThru
    Assert-That ($command -and $another.WaitForExit(10000) -and $another.ExitCode -eq 0) 'what it starts is the app'
    Close-Window $window
    [void](Wait-Until { -not (Get-AppWindow) })
}
# Where the app moves the original of a saved screenshot.
function Get-OriginalPath($file) { Join-Path (Split-Path $file) "Originals\$(Split-Path $file -Leaf)" }
function Remove-Saved($file) {
    $original = Get-OriginalPath $file
    Remove-Item $file, $original -ErrorAction SilentlyContinue
    $folder = Split-Path $original
    if ((Test-Path $folder) -and -not (Get-ChildItem $folder -Force)) { Remove-Item $folder }
}
function Test-Saving {
    $file = Join-Path ([Native]::ScreenshotsFolder()) 'snipscrub-check.png'
    # Of another size than the ones that were copied: otherwise it's one of those.
    $picture = New-Picture ('teapot' + '-1984-' + 'Marble') 700
    $picture.Save($file)
    try {
        $title = '^SnipScrub hid 1 thing$'
        $text = Wait-Until { Get-Notice | ForEach-Object { Find-Text $_ $title } } 20
        Assert-That $text 'a notice says that a password in a saved screenshot was hidden'
        $clean = Get-Saved $file
        Assert-That ($clean -and $clean -ne (Get-Pixels $picture)) 'the file is a clean one'
        $original = Get-Saved (Get-OriginalPath $file)
        Assert-That ($original -eq (Get-Pixels $picture)) 'the original is in a folder of its own'
        Click-Notice 'Undo'
        Assert-That (Wait-Until { (Get-Saved $file) -eq (Get-Pixels $picture) }) 'Undo brings it back'
        Assert-That (-not (Test-Path (Get-OriginalPath $file))) 'and leaves no second one'
    } finally {
        Remove-Saved $file
    }
}
# Win+PrtScn copies a screenshot of everything and saves it too. The file should
# always show what the clipboard shows.
function Test-Keys {
    $window = New-Object Windows.Forms.Form -Property @{ Text = 'Notes'; TopMost = $true; AutoSize = $true }
    $picture = New-Object Windows.Forms.PictureBox -Property @{ SizeMode = 'AutoSize' }
    $picture.Image = New-Picture ('saddle' + '-2358-' + 'Basalt')
    $window.Controls.Add($picture)
    $window.Show()
    [Windows.Forms.Application]::DoEvents()
    $folder = [Native]::ScreenshotsFolder()
    $before = @(Get-ChildItem $folder -File | ForEach-Object Name)
    $new = { Get-ChildItem $folder -File | Where-Object { $before -notcontains $_.Name } }
    [Native]::Press(@(0x5B, 0x2C))
    $file = Wait-Until { (& $new).FullName }
    Assert-That $file 'Win+PrtScn saves a screenshot'
    try {
        $original = Wait-Until { Get-Saved (Get-OriginalPath $file) } 20
        Assert-That $original 'its original moves to a folder of its own'
        $clean = Get-Copied
        Assert-That ($clean -and $clean -ne $original) 'the clean picture is on the clipboard'
        Assert-That (Wait-Until { (Get-Saved $file) -eq $clean }) 'and in the file'
        Click-Notice 'Undo'
        Assert-That (Wait-Until { (Get-Copied) -eq $original }) 'Undo brings the original back'
        Assert-That (Wait-Until { (Get-Saved $file) -eq $original }) 'in the file too'
    } finally {
        $window.Close()
        Remove-Saved $file
    }
}

if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Exe)) -ErrorAction SilentlyContinue) {
    'Quit SnipScrub first: only one copy runs at a time.'
    exit 1
}
if ($All) {
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    [void][Native]::ScreenshotsFolder()
}
$webViewFolder = Join-Path $env:LOCALAPPDATA 'io.github.mian-m-jahanzaib.snipscrub'
$isFirst = -not (Test-Path (Join-Path $webViewFolder 'settings.json'))
function Start-App {
    $script:app = Start-Process -FilePath $Exe -PassThru
    $null = $app.Handle # keeps the exit code readable
    $script:tray = Wait-Until { Get-Windows -Hidden | Where-Object { $_.Class -eq 'tray_icon_app' } }
    $script:iconId = Wait-Until { 1..5 | Where-Object { [Native]::HasIcon($tray.Handle, $_) } | Select-Object -First 1 }
}
Start-App
try {
    Assert-That $iconId 'the icon is in the notification area'
    if ($isFirst) {
        $window = Wait-Until { Get-AppWindow } 20
        Assert-That $window 'the first time, it opens its window'
        Press-Button $window 'Settings'
        Press-Button $window 'Quit SnipScrub'
        Assert-That ($app.WaitForExit(10000) -and $app.ExitCode -eq 0) 'Quit in the settings ends it'
        Start-App
    }
    Start-Sleep -Seconds 1
    Assert-That (-not (Get-AppWindow)) 'it starts with no window'

    Assert-That (Select-MenuItem 'Open SnipScrub') 'the menu has Open SnipScrub'
    $window = Wait-Until { Get-AppWindow } 20
    Assert-That $window 'it opens the window'
    # It depends on what's on the clipboard.
    $text = Wait-Until { Find-Text $window '^SnipScrub is on$|^Checking |^Couldn''t check |^Hide | hidden$' } 20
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
    Close-Window $window
    Assert-That (Wait-Until { -not (Get-AppWindow) -and -not (Get-WebViewProcesses) }) 'closing it ends the web view'
    Assert-That (-not $app.HasExited -and [Native]::HasIcon($tray.Handle, $iconId)) 'the app stays in the tray'

    $another = Start-Process -FilePath $Exe -PassThru
    $null = $another.Handle
    Assert-That ($another.WaitForExit(10000) -and $another.ExitCode -eq 0) 'another copy ends by itself'
    $window = Wait-Until { Get-AppWindow } 20
    Assert-That $window 'and the first opens its window'
    Close-Window $window
    Assert-That (Wait-Until { -not (Get-AppWindow) }) 'which closes'

    if ($All) {
        Test-Copying
        Test-Saving
        Test-Keys
        Test-Autostart
    }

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
