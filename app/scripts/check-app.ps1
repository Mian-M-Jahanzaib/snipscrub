# Checks the built tray app the way a user would use it: the first start, the icon,
# its menu, the window, closing it, starting the app again, and Quit. While the window
# is open it also watches for network connections, which there must be none of
# (docs/decisions/0007, 0011).
#
# Run it with `npm run check` after `npm run tauri build`. It takes about half a
# minute, and only touches windows and processes of the copy it starts. Like any
# copy, that one cleans a picture it finds on the clipboard.

param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\..\target\release\snipscrub-app.exe'),
    # The family name of an installed package, to check the app in there instead
    [string]$Package,
    # How long to watch for connections.
    [int]$Seconds = 20,
    # Also does what would get in the way of somebody who works on this PC: copies
    # pictures with a password on them, saves one in the Screenshots folder for a
    # moment, takes a screenshot of everything, clicks on its windows with the mouse,
    # has Windows start this copy for a moment, and opens a page in the browser.
    # `npm run check -- -All`
    [switch]$All
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\testing.ps1"

function Get-Notice { Get-Windows | Where-Object { $_.Title -eq 'SnipScrub notice' } }
function Get-MenuWindow { Get-Windows | Where-Object { $_.Class -eq '#32768' } | Select-Object -First 1 }

# What the taskbar sends the icon's own hidden window for a click. The class and
# the message are the tray-icon crate's. It only listens if Windows can say where the
# icon is, as it can whenever somebody clicks on it.
function Send-IconClick($mouseMessage) {
    if (-not [Native]::ShowsIcon($tray.Handle, $iconId)) {
        [Native]::OpenArrow()
        [void](Wait-Until { [Native]::ShowsIcon($tray.Handle, $iconId) })
    }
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
        Where-Object { $_.CommandLine -and $_.CommandLine.Contains($id) }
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
# Clicks with the mouse on what `$find` finds, once it's there and nothing covers it.
function Click-On([scriptblock]$find) {
    $clicked = Wait-Until {
        $found = & $find
        if (-not $found) { return }
        $place = $found.Current.BoundingRectangle
        [Native]::Click($app.Id, $place.X + $place.Width / 2, $place.Y + $place.Height / 2)
    } 20
    if (-not $clicked) { throw "Nothing to click on, or something covers it: $find" }
}
function Click-Notice($button) {
    Click-On { Get-Notice | ForEach-Object { Find-Text $_ "^$button$" } }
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
# What the window offers as long as there's no picture.
function Test-Example {
    [Windows.Forms.Clipboard]::SetText('not a picture')
    $front = [Native]::GetForegroundWindow()
    [void](Select-MenuItem 'Open SnipScrub')
    $window = Wait-Until { Get-AppWindow } 20
    # With the mouse: once a button is pressed the way a screen reader does it, the web
    # view's engine loses the focus when the window closes.
    Click-On { Find-Text $window '^Try it with an example$' 'Button' }
    Assert-That (Wait-Until { Find-Text $window '^5 things are hidden$' } 20) 'the example has five things to hide'
    Assert-That (-not (Get-Notice)) 'the window says so, and no notice'
    $example = Get-Saved (Join-Path $PSScriptRoot '..\src-tauri\example.png')
    $copied = Get-Copied
    Assert-That ($copied -and $copied -ne $example) 'a clean one is on the clipboard'
    Close-Window $window
    # Now somebody would paste it.
    Assert-That (Wait-Until { [Native]::GetForegroundWindow() -eq $front }) 'closing the window brings the focus back'
}
# The switch in the settings, and the list of what Windows starts.
function Test-Autostart {
    $list = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $listed = { (Get-ItemProperty $list -Name SnipScrub -ErrorAction SilentlyContinue).SnipScrub }
    if ($Package) {
        # There, Windows keeps a note for each package. 2 means on.
        $notes = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel'
        $listed = { (Get-ItemProperty "$notes\SystemAppData\$Package\SnipScrub").State -eq 2 }
        Assert-That (& $listed) 'Windows starts it when the user signs in'
    }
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
        Assert-That ($command -eq $(if ($Package) { $true } else { "`"$((Get-Item $Exe).FullName)`"" })) 'with the switch on, it does'
    } finally {
        if ($Package) {}
        elseif ($before) { Set-ItemProperty $list -Name SnipScrub -Value $before }
        else { Remove-ItemProperty $list -Name SnipScrub -ErrorAction SilentlyContinue }
    }
    if (-not $Package) {
        # The way Windows does it
        $another = Start-Process cmd.exe "/s /c `"$command`"" -WindowStyle Hidden -PassThru
        Assert-That ($command -and $another.WaitForExit(10000) -and $another.ExitCode -eq 0) 'what it starts is the app'
    }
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
        Remove-Item $file
        $gone = { -not [Windows.Forms.Clipboard]::ContainsImage() }
        Assert-That (Wait-Until $gone) 'a deleted screenshot goes off the clipboard'
        [void](Select-MenuItem 'Open SnipScrub')
        $page = Wait-Until { Get-AppWindow } 20
        Assert-That (Wait-Until { Find-Text $page '^SnipScrub is on$' } 20) 'and the window doesn''t show it'
        Close-Window $page
        [void](Wait-Until { -not (Get-AppWindow) })
    } finally {
        $window.Close()
        Remove-Saved $file
    }
}

if (Get-Running) {
    'Quit SnipScrub first: only one copy runs at a time.'
    exit 1
}
if ($All) {
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    [void][Native]::ScreenshotsFolder()
}
$id = 'io.github.mian-m-jahanzaib.snipscrub'
# The link to the guide for reports. Windows decides what opens it, so this looks for any
# program that was started with its address.
function Test-Link {
    [void](Select-MenuItem 'Open SnipScrub')
    $window = Wait-Until { Get-AppWindow } 20
    Press-Button $window 'Settings'
    [void](Wait-Until { Find-Text $window '^report a mistake$' 'Button' } 20)
    Press-Button $window 'report a mistake'
    $address = 'https://github.com/Mian-M-Jahanzaib/snipscrub/blob/main/docs/report-a-mistake.md'
    $browser = Wait-Until { Get-CimInstance Win32_Process | Where-Object { "$($_.CommandLine)".Contains($address) } } 20
    Assert-That $browser "a link opens in the browser: $($browser.Name | Select-Object -Unique)"
    $browser | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Close-Window $window
    [void](Wait-Until { -not (Get-AppWindow) })
}
# Windows keeps what an app in a package writes there with the package.
$data = if ($Package) { "$env:LOCALAPPDATA\Packages\$Package\LocalCache\Local" } else { $env:LOCALAPPDATA }
$isFirst = -not (Test-Path "$data\$id\settings.json")
# Starts a copy, the way the Start menu does if it's in a package. Then Windows doesn't say
# which process that is, and one that ends at once is never seen.
function Start-Copy {
    if ($Package) {
        $before = @(Get-Running | ForEach-Object Id)
        Start-Process "shell:AppsFolder\$Package!App"
        $copy = Wait-Until { Get-Running | Where-Object { $before -notcontains $_.Id } }
    } else {
        $copy = Start-Process $Exe -PassThru
    }
    if ($copy) { $null = $copy.Handle } # keeps the exit code readable
    $copy
}
function Start-App {
    $script:app = Start-Copy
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
    # WM_GETICON, for the small one in the title bar and the big one for the taskbar
    $icons = 0, 1 | ForEach-Object { [Native]::SendMessage($window.Handle, 0x007F, [IntPtr]$_, [IntPtr]0) }
    Assert-That ($icons -notcontains [IntPtr]0 -and $icons[0] -ne $icons[1]) 'which has an icon in both sizes'
    # It depends on what's on the clipboard.
    $pattern = '^SnipScrub is on$|^Checking |^Couldn''t check |^Hide | hidden$|^Nothing private found$'
    $text = Wait-Until { Find-Text $window $pattern } 20
    Assert-That $text "the window shows its page: $($text.Current.Name)"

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

    $another = Start-Copy
    Assert-That (-not $another -or ($another.WaitForExit(10000) -and $another.ExitCode -eq 0)) 'another copy ends by itself'
    $window = Wait-Until { Get-AppWindow } 20
    Assert-That $window 'and the first opens its window'
    Close-Window $window
    Assert-That (Wait-Until { -not (Get-AppWindow) }) 'which closes'

    if ($All) {
        Test-Example
        Test-Copying
        Test-Saving
        Test-Keys
        Test-Autostart
        Test-Link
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
