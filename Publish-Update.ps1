param([Parameter(Mandatory)][ValidatePattern('^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$')][string]$Version,[switch]$PrepareOnly,[switch]$Resume)
$ErrorActionPreference='Stop'
if($PSVersionTable.PSVersion.Major -lt 7){
 $options=@();if($PrepareOnly){$options+='-PrepareOnly'};if($Resume){$options+='-Resume'}
 & pwsh -NoProfile -File $PSCommandPath -Version $Version @options
 exit $LASTEXITCODE
}
Set-Location $PSScriptRoot
[Environment]::CurrentDirectory=$PSScriptRoot
. ./Update/Signing.ps1
. ./Update/Authenticode.ps1
$identity=Get-AeroPublisher
$repo='Tylerpro09/Aero-Updates'
$tag="v$Version"
$folder="$PSScriptRoot\dist"
$names=@('Setup.exe','Aero.exe','AeroUpdater.exe','Aero-Portable.zip')
function Test-Bundle($directory){
 foreach($binary in 'Aero.exe','Setup.exe','AeroUpdater.exe'){Assert-AeroSignature $identity (Join-Path $directory $binary)}
 Assert-AeroSignature $identity "$folder\AeroUpdater.exe"
 $p=Start-Process "$folder\AeroUpdater.exe" -ArgumentList ('verify "' + $directory + '"') -PassThru -WindowStyle Hidden -Wait
 if($p.ExitCode){throw "Verificación fallida en $directory"}
}
$ref=Invoke-GitHubApi 'git/ref/heads/main'
$head=$ref.object.sha
function Read-Remote($path){
 $blob=Invoke-GitHubApi "contents/$($path)?ref=$head"
 return $utf8.GetString([Convert]::FromBase64String($blob.content))
}
$previous=(Read-Remote 'update.json'|ConvertFrom-Json).version
if($previous -and [version]$Version -le [version]$previous){throw "La versión ya existe o es anterior a $previous"}
$metadata=(cargo metadata --format-version 1 --no-deps |ConvertFrom-Json)
if($LASTEXITCODE -or $metadata.packages[0].version -cne $Version){throw 'La versión debe coincidir con Cargo.toml'}
$notes="Aero $Version para Windows x64. Instalador, navegador y actualizador con firmas RSA separadas. El ZIP incluye el modo portátil."
if(Test-Path "Update/$Version.md"){$notes=Get-Content "Update/$Version.md" -Raw}
if(!$Resume){
 $rsa=Get-Signer
 try{
   $env:AERO_SIGNING_XML_B64=$null
   (Get-Content Update/AeroUpdater.cs -Raw) -replace 'AssemblyVersion\("[0-9.]+"\)',"AssemblyVersion(`"$Version`")"|Set-Content Update/AeroUpdater.cs -NoNewline
   (Get-Content setup.iss -Raw) -replace 'AppVersion=[0-9.]+',"AppVersion=$Version"|Set-Content setup.iss -NoNewline
   & ./Build.ps1
   $smoke=Start-Process "$folder\Aero.exe" -ArgumentList '--test https://example.com' -WindowStyle Hidden -PassThru -WorkingDirectory $PSScriptRoot
   if(!$smoke.WaitForExit(60000) -or $smoke.ExitCode -ne 0 -or (Get-Content test.log -Raw) -notmatch 'true Example Domain https://example.com'){throw 'Prueba WebView2 fallida'}
   New-Manifest $folder $Version
 }finally{$rsa.Dispose()}
}
if((Get-Content "$folder/update.json" -Raw|ConvertFrom-Json).version -cne $Version){throw 'Versión local incorrecta'}
Test-Bundle $folder
if($PrepareOnly){return}
$assets=@($names|ForEach-Object {Join-Path $folder $_})
if(!$Resume){
 gh release create $tag @assets --repo $repo --target main --draft --title "Aero $Version" --notes $notes
 if($LASTEXITCODE){throw 'No se pudo generar el borrador'}
}
$release=gh release view $tag --repo $repo --json isDraft,assets,tagName|ConvertFrom-Json
if($LASTEXITCODE -or $release.tagName -cne $tag){throw 'No se encontró la publicación'}
foreach($n in $names){if(($release.assets|Where-Object name -eq $n).size -ne (Get-Item "$folder/$n").Length){throw "Falta $n"}}
$verify=Join-Path $env:TEMP ("AeroVerify-"+[guid]::NewGuid())
New-Item -ItemType Directory $verify|Out-Null
try{
 Copy-Item "$folder/update.json","$folder/update.json.sig" $verify
 if($release.isDraft){
   gh release download $tag --repo $repo --dir $verify
   if($LASTEXITCODE){throw 'Descarga de borrador fallida'}
   Test-Bundle $verify
   gh release edit $tag --repo $repo --draft=false --latest
   if($LASTEXITCODE){throw 'No se pudo publicar el lanzamiento'}
 }
 foreach($n in $names){
   Invoke-WebRequest "https://github.com/$repo/releases/download/$tag/$n" -OutFile "$verify/$n" -MaximumRetryCount 3 -RetryIntervalSec 3
 }
 Test-Bundle $verify
 if((Invoke-GitHubApi 'releases/latest').tag_name -cne $tag){throw 'La versión publicada no es la última estable'}
 $history=Read-Remote 'CHANGELOG.md'
 $body=Get-Content "$verify/update.json" -Raw
 $files=@{'update.json'=$body;'update.json.sig'=(Get-Content "$verify/update.json.sig" -Raw);'channels/stable.json'=$body;'channels/stable.json.sig'=(Get-Content "$verify/update.json.sig" -Raw);'CHANGELOG.md'=($history.TrimEnd()+[Environment]::NewLine+[Environment]::NewLine+"## $tag"+[Environment]::NewLine+$notes+[Environment]::NewLine)}
 Set-Distribution $files "Distribuir Aero $tag tras verificar los cuatro paquetes" $head
 Write-Host "https://github.com/$repo/releases/tag/$tag"
}finally{
 $resolved=(Resolve-Path -LiteralPath $verify).Path
 if((Split-Path $resolved) -eq (Resolve-Path $env:TEMP).Path -and (Split-Path $resolved -Leaf) -match '^AeroVerify-[0-9a-f-]{36}$'){Remove-Item -LiteralPath $resolved -Recurse -Force}
}
