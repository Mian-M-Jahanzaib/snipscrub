# What the checks in this folder have in common: they find the windows of the process
# in `$app`, and read and press what's in them the way a screen reader does.

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Native {
    delegate bool EnumProc(IntPtr window, IntPtr extra);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct Point { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct IconId { public uint Size; public IntPtr Window; public uint Id; public Guid Guid; }
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr extra);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr menu, uint item, StringBuilder text, int size, uint flags);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr result);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref IconId id, out Rect rect);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string name, string title);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window, uint which);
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

    // Whether the taskbar has an icon with this id, and can say where: on Windows 10, it
    // can't as long as the icon is behind the arrow.
    public static bool HasIcon(IntPtr window, uint id) { return FindIcon(window, id) >= 0; }
    public static bool ShowsIcon(IntPtr window, uint id) { return FindIcon(window, id) == 0; }
    static int FindIcon(IntPtr window, uint id) {
        var icon = new IconId { Window = window, Id = id };
        icon.Size = (uint)Marshal.SizeOf(icon);
        Rect rect;
        return Shell_NotifyIconGetRect(ref icon, out rect);
    }

    // Clicks the arrow in Windows 10's taskbar.
    public static void OpenArrow() {
        var taskbar = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
        var corner = FindWindowEx(taskbar, IntPtr.Zero, "TrayNotifyWnd", null);
        var arrow = FindWindowEx(corner, IntPtr.Zero, "Button", null);
        PostMessage(arrow, 0x00F5 /* BM_CLICK */, IntPtr.Zero, IntPtr.Zero);
    }

    // Windows only makes it for the first screenshot, unless somebody asks.
    public static string ScreenshotsFolder() {
        return SHGetKnownFolderPath(new Guid("b7bede81-df94-4682-a7d8-57a52620b86f"), 0x8000 /* create it */, IntPtr.Zero);
    }

    // Clicks with the mouse, but only if a window of this process is there. Anything else
    // isn't the check's: a click into a console window, for one, stops what runs in it.
    public static bool Click(uint process, double x, double y) {
        SetThreadDpiAwarenessContext(new IntPtr(-4)); // counts in the screen's own pixels
        var point = new Point { X = (int)x, Y = (int)y };
        uint owner; GetWindowThreadProcessId(GetAncestor(WindowFromPoint(point), 2 /* root */), out owner);
        if (owner != process) return false;
        SetCursorPos(point.X, point.Y);
        mouse_event(2 /* down */, 0, 0, 0, UIntPtr.Zero);
        mouse_event(4 /* up */, 0, 0, 0, UIntPtr.Zero);
        return true;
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
function Get-Running { Get-Process snipscrub-app -ErrorAction SilentlyContinue }

# What a window or the page in it has that's called like this.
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
