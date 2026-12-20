$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot/.."
New-Item -Force -ItemType Directory dist|Out-Null
& "$env:windir/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /target:winexe /win32icon:assets\Aero.ico /platform:x64 /optimize+ /win32manifest:Update\windows.manifest /resource:Update\public.xml,key /r:System.Web.Extensions.dll /r:System.IO.Compression.dll /r:System.Windows.Forms.dll /r:System.Drawing.dll /out:dist\AeroUpdater.exe Update\AeroUpdater.cs
if($LASTEXITCODE){throw 'Error de compilación de AeroUpdater'}
