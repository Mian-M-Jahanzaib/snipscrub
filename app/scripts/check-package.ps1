# Installs the package that `npm run package` makes, checks the app in it, and removes it
# again. Windows only installs signed ones, and it's the Store that signs them. So this signs
# a copy with a certificate that's made up for it, and has Windows trust that for a moment.
# It takes an administrator, and is only for a PC where nobody uses SnipScrub, such as
# GitHub's. `npm run check-package`

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\testing.ps1"
. "$PSScriptRoot\windows-sdk.ps1"

$folder = Join-Path $PSScriptRoot '..\..\target\store'
$identity = ([xml](Get-Content (Join-Path $folder 'files\AppxManifest.xml'))).Package.Identity
if (Get-AppxPackage $identity.Name) {
    'SnipScrub is on this PC already, and this check would remove it, settings and all.'
    exit 1
}
$signed = Join-Path $folder 'signed.msix'
Copy-Item (Join-Path $folder '*_x64.msix') $signed
$subject = @{ Type = 'CodeSigningCert'; Subject = $identity.Publisher }
$certificate = New-SelfSignedCertificate @subject -CertStoreLocation Cert:\CurrentUser\My
$file = Join-Path $folder 'certificate.cer'
[void](Export-Certificate -Cert $certificate -FilePath $file)
$trusted = Import-Certificate -FilePath $file -CertStoreLocation Cert:\LocalMachine\TrustedPeople
try {
    Invoke-Tool signtool sign /fd SHA256 /sha1 $certificate.Thumbprint $signed
    Add-AppxPackage $signed
    $installed = Get-AppxPackage $identity.Name
    Assert-That $installed "Windows installs $($installed.PackageFullName)"
    & "$PSScriptRoot\check-app.ps1" -Package $installed.PackageFamilyName -All | Tee-Object -Variable said
    Assert-That ($said[-1] -eq 'all good') 'the app does what it should'
} finally {
    Get-AppxPackage $identity.Name | Remove-AppxPackage
    Remove-Item $trusted.PSPath, $certificate.PSPath
}
Assert-That (-not (Get-AppxPackage $identity.Name)) 'Windows removes it'
if ($script:failures) { "$script:failures failed"; exit 1 }
'all good'
