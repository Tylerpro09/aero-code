param([switch]$Comprobar,[switch]$Reanudar)
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot/.."
[Environment]::CurrentDirectory=$pwd.Path
$app=(Get-Content Cargo.toml -Raw)
if($app -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'){throw 'Versión incorrecta en Cargo.toml'}
$version=$Matches[1]
Write-Host "Aero $version | Tylerpro09/Aero-Updates"
foreach($command in 'cargo','pwsh','gh'){Get-Command $command -ErrorAction Stop | Out-Null}
if(!(Test-Path "$HOME/AppData/Local/Programs/Inno Setup 6/ISCC.exe")){Get-Command ISCC.exe -ErrorAction Stop|Out-Null}
. ./Update/Signing.ps1
$rsa=Get-Signer
try {
 $bytes=[Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
 $hash=[Security.Cryptography.HashAlgorithmName]::SHA256
 $padding=[Security.Cryptography.RSASignaturePadding]::Pkcs1
 $proof=$rsa.SignData($bytes,$hash,$padding)
 if(!$rsa.VerifyData($bytes,$proof,$hash,$padding)){throw 'Firma de prueba incorrecta'}
}finally{$rsa.Dispose()}
if($Comprobar){
 & ./Update/Compile.ps1
 cargo test --release --locked --offline
 if($LASTEXITCODE){throw 'Fallaron las pruebas locales'}
 Write-Host 'Firma, compilación del actualizador y pruebas correctas. Sin publicación.'
 return
}
gh auth status --hostname github.com *> $null
if($LASTEXITCODE){
 gh auth login --hostname github.com --web --git-protocol https --skip-ssh-key
 if($LASTEXITCODE){throw 'No se pudo iniciar sesión'}
}
$user=gh api user --jq .login
if($LASTEXITCODE -or $user -ne 'Tylerpro09'){throw 'Selecciona la cuenta Tylerpro09 en GitHub CLI'}
$latest=gh api repos/Tylerpro09/Aero-Updates/releases/latest --jq .tag_name
if($LASTEXITCODE -or $latest -notmatch '^v(\d+\.\d+\.\d+)$'){throw 'No se pudo comprobar la versión estable'}
$prev=[version]$Matches[1]
if([version]$version -lt $prev -or (!$Reanudar -and [version]$version -eq $prev)){throw "GitHub ya tiene $latest. Se requiere código con una versión superior."}
if((Read-Host "Escribe PUBLICAR para distribuir Aero $version") -cne 'PUBLICAR'){Write-Host 'Cancelado';return}
& ./Publish-Update.ps1 -Version $version -Resume:$Reanudar
