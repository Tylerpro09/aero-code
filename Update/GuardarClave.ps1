$ErrorActionPreference='Stop'
. "$PSScriptRoot/Signing.ps1"
$rsa=Get-Signer
$rsa.Dispose()
Write-Host "Clave protegida verificada en $env:LOCALAPPDATA\AeroSigning\release.dpapi"
