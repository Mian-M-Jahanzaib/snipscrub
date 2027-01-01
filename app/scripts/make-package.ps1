# Makes the package for the Microsoft Store out of what `npm run installer` has built, in
# ..\target\store. Nobody can install it as it is: the Store signs it
# (docs/decisions/0037). `npm run package`

param(
    # Who it's from, as the Partner Center says it under Product identity
    [string]$Name = 'MianM.Jahanzaib.SnipScrub',
    [string]$Publisher = 'CN=747B43E8-B6F6-47A5-8C3C-B95C42006ABE',
    [string]$PublisherName = 'Mian M. Jahanzaib'
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\windows-sdk.ps1"

$app = Split-Path $PSScriptRoot
$output = Join-Path $app '..\target\store'
$files = Join-Path $output 'files'
if (Test-Path $output) { Remove-Item $output -Recurse }
[void](New-Item $files -ItemType Directory)

# The same as in the installer: the app, what it needs, and the licenses
$exe = Join-Path $app '..\target\release\snipscrub-app.exe'
Copy-Item $exe $files
$source = Join-Path $app 'src-tauri'
$parts = (Get-Content (Join-Path $source 'installer.conf.json') -Raw | ConvertFrom-Json).bundle.resources
foreach ($part in $parts.PSObject.Properties) {
    $to = Join-Path $files $part.Value
    [void](New-Item (Split-Path $to) -ItemType Directory -Force)
    Copy-Item (Join-Path $source $part.Name) $to
}
$component = 'Microsoft.VisualStudio.Component.VC.Redist.14.Latest'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$studio = & $vswhere -latest -products * -requires $component -property installationPath
$runtime = Get-Item "$studio\VC\Redist\MSVC\14.*\x64\Microsoft.VC*.CRT" |
    Sort-Object { [version]$_.Parent.Parent.Name } | Select-Object -Last 1
Copy-Item (Join-Path $runtime '*.dll') $files

node (Join-Path $PSScriptRoot 'make-icons.mjs') (Join-Path $files 'images')

# The Store doesn't take versions that begin with 0, and wants the last number for itself.
$built = [version](Get-Item $exe).VersionInfo.FileVersion
$version = '{0}.{1}.{2}.0' -f ($built.Major + 1), $built.Minor, $built.Build
$manifest = Get-Content (Join-Path $app 'store\AppxManifest.xml') -Raw
$values = @{ Name = $Name; Publisher = $Publisher; PublisherName = $PublisherName; Version = $version }
foreach ($key in $values.Keys) { $manifest = $manifest.Replace("{$key}", $values[$key]) }
$manifestFile = Join-Path $files 'AppxManifest.xml'
[IO.File]::WriteAllText($manifestFile, $manifest)

# Which picture is for which size
$config = Join-Path $output 'pictures.xml'
Invoke-Tool makepri createconfig /cf $config /dq en-US /o
# Otherwise it's told for some sizes in files of their own, which a single package can't use.
$xml = [xml](Get-Content $config)
[void]$xml.resources.RemoveChild($xml.resources.packaging)
$xml.Save($config)
Invoke-Tool makepri new /pr $files /cf $config /mn $manifestFile /of (Join-Path $files 'resources.pri') /o
$package = Join-Path $output "SnipScrub_${version}_x64.msix"
Invoke-Tool makeappx pack /d $files /p $package /o
"$package, $([int]((Get-Item $package).Length / 1MB)) MB"
