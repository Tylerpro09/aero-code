param([Parameter(Mandatory)][ValidateSet('build','package','verify','test')][string]$Phase)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$env:Path="$HOME\.cargo\bin;"+$env:Path
function Test-AeroSigned($file) {
 $sig=Get-AuthenticodeSignature $file
 if($sig.Status -ne 'Valid' -or !$sig.TimeStamperCertificate -or $sig.SignerCertificate.Subject -notmatch '(^|, )O=SignPath Foundation(,|$)'){throw "Invalid SignPath signature: $file"}
}
if($Phase -in 'build','test'){
 ./Update/Compile.ps1
 cargo test --release --locked
 if($LASTEXITCODE){throw 'Tests failed'}
 cargo build --release --locked
 if($LASTEXITCODE){throw 'Build failed'}
 Copy-Item target/release/aero.exe dist/Aero.exe -Force
 Compress-Archive -Path dist/Aero.exe,dist/AeroUpdater.exe -DestinationPath programs.zip -Force
 if($Phase -eq 'build'){return}
}else{
 Expand-Archive signed.zip dist -Force
 Test-AeroSigned dist/Aero.exe
 Test-AeroSigned dist/AeroUpdater.exe
}
if($Phase -ne 'verify'){
 $runtime='MicrosoftEdgeWebview2Setup.exe'
 if(!(Test-Path $runtime)){Invoke-WebRequest -UseBasicParsing 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $runtime}
 $cert=Get-AuthenticodeSignature $runtime
 if($cert.Status -ne 'Valid' -or $cert.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation,'){throw 'Invalid WebView2 installer'}
 $compiler="$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe"
 if(!(Test-Path $compiler)){$compiler=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6/ISCC.exe'}
 & $compiler /Q setup.iss
 if($LASTEXITCODE){throw 'Setup failed'}
 if($Phase -eq 'package'){return}
}else{
 Test-AeroSigned signed/Setup.exe
 Copy-Item signed/Setup.exe dist/Setup.exe -Force
}
Set-Content portable.flag Aero -Encoding ascii
Compress-Archive -Path dist/Aero.exe,dist/AeroUpdater.exe,portable.flag,README.md -DestinationPath dist/Aero-Portable.zip -Force
Get-ChildItem dist -File | Select-Object Name,Length