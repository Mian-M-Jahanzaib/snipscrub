# Installs the app the way people do, with the installer that `npm run installer` makes,
# checks it there, updates it and removes it again. That's only for a PC where nobody uses
# SnipScrub, such as GitHub's. `npm run check-installer`

param(
    [string]$Setup = (Join-Path $PSScriptRoot '..\..\target\release\bundle\nsis\*-setup.exe'),
    # Where it puts pictures of the installer
    [string]$Pictures = (Join-Path $PSScriptRoot '..\..\target\pictures')
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\testing.ps1"
Add-Type -AssemblyName System.Drawing

$Setup = (Get-Item $Setup).FullName
$folder = Join-Path $env:LOCALAPPDATA 'SnipScrub'
$exe = Join-Path $folder 'snipscrub-app.exe'
$data = Join-Path $env:LOCALAPPDATA 'io.github.mian-m-jahanzaib.snipscrub'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'SnipScrub.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'SnipScrub.lnk'
$windows = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'

# What Windows starts when the user signs in
function Get-Autostart {
    (Get-ItemProperty "$windows\Run" -Name SnipScrub -ErrorAction SilentlyContinue).SnipScrub
}
# Starts the installed app, and waits for its icon.
function Start-Installed {
    $script:app = Start-Process $exe -PassThru
    [void](Wait-Until { Get-Windows -Hidden | Where-Object { $_.Class -eq 'tray_icon_app' } })
}
# Runs the installer or the uninstaller without a window.
function Invoke-Quietly($file, $options) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process $file $options -PassThru
    $null = $process.Handle # keeps the exit code readable
    $ended = $process.WaitForExit(120000)
    # The uninstaller goes on in a copy, as it can't delete the file it runs from.
    [void](Wait-Until { -not (Get-Process | Where-Object { $_.Path -like '*\~nsu*.tmp\*' }) } 120)
    # Half a minute is how long it waits for an app that doesn't quit when it's told to.
    $seconds = [int]$clock.Elapsed.TotalSeconds
    Assert-That ($ended -and $process.ExitCode -eq 0 -and $seconds -lt 30) "$(Split-Path $file -Leaf) $options takes $seconds seconds"
}
# Takes a picture of a window, with what's around it.
function Save-Picture($window, $name) {
    $place = [Windows.Automation.AutomationElement]::FromHandle($window.Handle).Current.BoundingRectangle
    $picture = New-Object Drawing.Bitmap ([int]$place.Width), ([int]$place.Height)
    $canvas = [Drawing.Graphics]::FromImage($picture)
    $canvas.CopyFromScreen([int]$place.X, [int]$place.Y, 0, 0, $picture.Size)
    $picture.Save((Join-Path $Pictures "$name.png"))
}
# Opens the installer as a double-click does, and waits for what comes of that: the app's window.
function Invoke-Setup($name) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $script:app = Start-Process $Setup -PassThru
    $null = $app.Handle # keeps the exit code readable
    $window = Wait-Until { Get-Windows | Where-Object { $_.Title -like 'SnipScrub Setup*' } } 30
    Assert-That $window 'the installer opens a window'
    Start-Sleep -Milliseconds 300
    if ($window) { Save-Picture $window $name }
    $ended = $app.WaitForExit(120000)
    Assert-That ($ended -and $app.ExitCode -eq 0) "it asks nothing, and is done after $([int]$clock.Elapsed.TotalSeconds) seconds"
    # It's there within 15 seconds, unless the machine stalls: then this says how long it took.
    $script:app = Wait-Until { Get-Running | Where-Object { [Native]::Windows($_.Id, $false) -match '\|SnipScrub$' } } 90
    Assert-That ($app -and $app.Path -eq $exe) "then the app's window opens, $([int]$clock.Elapsed.TotalSeconds) seconds after the start"
    if (-not $app) {
        Get-Process snipscrub-app, msedgewebview2 -ErrorAction SilentlyContinue |
            Format-Table Name, Id, StartTime, CPU, Responding -AutoSize | Out-String | Write-Host
    }
    Assert-That (Wait-Until { @(Get-Running).Count -eq 1 }) 'of one copy'
}

if ((Test-Path $folder) -or (Test-Path $data)) {
    'SnipScrub is on this PC already, and this check would remove it, settings and all.'
    exit 1
}
[void](New-Item $Pictures -ItemType Directory -Force)

'The first time'
Invoke-Setup 'installing'
$window = Get-AppWindow
Assert-That (Wait-Until { Find-Text $window '^SnipScrub is on$' } 20) 'and says that it''s on'
Assert-That ([Native]::GetForegroundWindow() -eq $window.Handle) 'it''s in front'
Assert-That ((Get-Autostart) -eq "`"$exe`"") 'Windows will start it when the user signs in'
Assert-That (Find-Text $window 'starts with Windows') 'and the window says so'
Assert-That (Test-Path $startMenu) 'it''s in the Start menu'
Assert-That (-not (Test-Path $desktop)) 'but not on the desktop'
$entry = Get-ItemProperty "$windows\Uninstall\SnipScrub"
Assert-That ($entry.DisplayName -eq 'SnipScrub') "Windows lists it as $($entry.DisplayName) $($entry.DisplayVersion) by $($entry.Publisher), $([int]($entry.EstimatedSize / 1024)) MB"
# Not every PC has these in Windows' own folder.
$needed = 'onnxruntime.dll', 'msvcp140.dll', 'msvcp140_1.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'
$loaded = (Get-Process -Id $app.Id).Modules | Where-Object { $needed -contains $_.ModuleName }
$own = @($loaded | Where-Object { (Split-Path $_.FileName) -eq $folder })
Assert-That ($own.Count -eq $needed.Count) "it uses what was installed with it: $($own.ModuleName -join ', ')"
Assert-That (@(Get-ChildItem (Join-Path $folder 'licenses')).Count -ge 5) 'the licenses are there'
Press-Button $window 'Settings'
Press-Button $window 'Quit SnipScrub'
Assert-That ($app.WaitForExit(10000)) 'Quit ends it'

'The installed app'
& "$PSScriptRoot\check-app.ps1" -Exe $exe -All | Tee-Object -Variable said
Assert-That ($said[-1] -eq 'all good') 'it does what it should'

'An update, while it runs'
Start-Installed
$before = $app
$settings = Get-Content (Join-Path $data 'settings.json') -Raw
Copy-Item $startMenu $desktop # as somebody may have done
Invoke-Setup 'updating'
Assert-That $before.HasExited 'the old one has ended'
Assert-That ((Get-Content (Join-Path $data 'settings.json') -Raw) -eq $settings) 'the settings are as they were'
Assert-That ((Get-Autostart) -eq "`"$exe`"") 'Windows still starts it'
Assert-That (Test-Path $desktop) 'an icon on the desktop is still there'
Remove-Item $desktop

'An update that nobody sees'
$before = $app
Invoke-Quietly $Setup '/S'
Assert-That $before.HasExited 'the old one ends'
$app = Wait-Until { Get-Running } 20
Assert-That $app 'the new one starts'
Start-Sleep -Seconds 2
Assert-That (-not (Get-AppWindow)) 'without a window'
Assert-That (-not (Test-Path $desktop)) 'and without an icon on the desktop'

'Removed, and installed again'
Invoke-Quietly (Join-Path $folder 'uninstall.exe') '/S'
Assert-That (-not (Get-Autostart)) 'Windows doesn''t look for it anymore'
Invoke-Quietly $Setup '/S'
Assert-That (-not (Get-Running)) 'it doesn''t start by itself, as it didn''t run'
Start-Installed
Assert-That (Wait-Until { (Get-Autostart) -eq "`"$exe`"" }) 'but then Windows starts it again'

'Removing it, while it runs'
Invoke-Quietly (Join-Path $folder 'uninstall.exe') '/S'
Assert-That (-not (Test-Path $folder)) 'its folder is gone'
Assert-That (-not (Get-Running)) 'it doesn''t run'
Assert-That (-not (Get-Autostart)) 'Windows doesn''t start it'
Assert-That (-not ((Test-Path $startMenu) -or (Test-Path $desktop))) 'it''s not in the Start menu or on the desktop'
Assert-That (-not (Test-Path "$windows\Uninstall\SnipScrub")) 'Windows doesn''t list it'
Assert-That (Test-Path (Join-Path $data 'settings.json')) 'the settings are still there'
Invoke-Quietly $Setup '/S'
Invoke-Quietly (Join-Path $folder 'uninstall.exe') '/S /DELETEAPPDATA'
Assert-That (-not (Test-Path $data)) 'they go too if somebody wants that'

if ($script:failures) { "$script:failures failed"; exit 1 }
'all good'
