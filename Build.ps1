$ErrorActionPreference="Stop"
Set-Location $PSScriptRoot
. ./Update/Authenticode.ps1
$publisher=Get-AeroPublisher
& ./Update/Compile.ps1
Add-AeroSignature $publisher 'dist/AeroUpdater.exe'
cargo test --release --locked
if($LASTEXITCODE){throw "Pruebas fallidas"}
cargo build --release --locked
if($LASTEXITCODE){throw "Error de compilación"}
Copy-Item target/release/aero.exe dist/Aero.exe -Force
Add-AeroSignature $publisher 'dist/Aero.exe'
$runtime="MicrosoftEdgeWebview2Setup.exe"
if(!(Test-Path $runtime)){Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $runtime}
$sig=Get-AuthenticodeSignature $runtime
if($sig.Status -ne "Valid" -or $sig.SignerCertificate.Subject -notmatch "O=Microsoft Corporation,"){throw "Firma no válida"}
$iscc="$HOME/AppData/Local/Programs/Inno Setup 6/ISCC.exe"
if(!(Test-Path $iscc)){$iscc="ISCC.exe"}
& $iscc /Q setup.iss
if($LASTEXITCODE){throw "Falló Inno Setup"}
Add-AeroSignature $publisher 'dist/Setup.exe'
Set-Content portable.flag 'Aero'
Compress-Archive -Path dist/Aero.exe,dist/AeroUpdater.exe,portable.flag,README.md -DestinationPath dist/Aero-Portable.zip -Force
Compress-Archive -Path src,Update,assets,build.rs,Publicar-Actualizacion.bat,Publish-Update.ps1,Cargo.toml,Cargo.lock,setup.iss,Build.ps1,README.md,Arquitectura.md,Rendimiento.md -DestinationPath dist/Aero-Fuentes.zip -Force
