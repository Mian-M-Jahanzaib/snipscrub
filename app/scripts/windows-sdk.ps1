# Runs one of the Windows SDK's tools, of the newest version there is.
function Invoke-Tool($name) {
    $tool = Get-Item "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\$name.exe" |
        Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
    $said = & $tool $args
    if ($LASTEXITCODE) { throw "$name failed:`n$($said -join "`n")" }
}
