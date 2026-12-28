$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
cargo test --release --locked
if($LASTEXITCODE){throw 'Tests failed'}
cargo build --release --locked
if($LASTEXITCODE){throw 'Build failed'}
$artifacts=(cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
Copy-Item (Join-Path $artifacts 'release\aero-motor.exe') .\AeroMotor.exe -Force
& "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:winexe /platform:x64 /win32icon:..\assets\Aero.ico /r:System.Security.dll /r:System.Web.Extensions.dll /r:System.Windows.Forms.dll /r:System.Drawing.dll /out:Aero.exe Profiles.cs ProfileUI.cs
if($LASTEXITCODE){throw 'Profiles build failed'}
& "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:winexe /platform:x64 /win32icon:..\assets\Aero.ico /win32manifest:..\Update\windows.manifest /resource:..\Update\public.xml,key /r:System.Web.Extensions.dll /r:System.Windows.Forms.dll /r:System.IO.Compression.dll /out:AeroUpdater.exe DevUpdate.cs
if($LASTEXITCODE){throw 'Updater build failed'}
$p=Start-Process .\Aero.exe -ArgumentList '--selftest --window-test' -WindowStyle Hidden -PassThru -Wait
if($p.ExitCode){throw 'Profile tests failed'}
foreach($file in 'Aero.exe','AeroMotor.exe','AeroUpdater.exe'){
 if((Get-AuthenticodeSignature $file).Status -ne 'NotSigned'){throw "Unexpected signature state: $file"}
}
Write-Host 'Dev build ready. Local unsigned binaries.'
