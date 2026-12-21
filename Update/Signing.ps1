$ErrorActionPreference='Stop'
$utf8=[Text.UTF8Encoding]::new($false)
function Write-Utf8($path,$text){[IO.File]::WriteAllText([IO.Path]::GetFullPath($path),$text,$utf8)}
function Get-Signer {
 $rsa=[Security.Cryptography.RSA]::Create()
 if($env:AERO_SIGNING_XML_B64){
   $rsa.FromXmlString($utf8.GetString([Convert]::FromBase64String($env:AERO_SIGNING_XML_B64)))
 } else {
   $file=Join-Path $env:LOCALAPPDATA 'AeroSigning\release.dpapi'
   if(!(Test-Path $file)){throw 'Falta la clave de firma de Aero en esta cuenta de Windows.'}
   $rsa.FromXmlString($utf8.GetString([Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($file),$null,'CurrentUser')))
 }
 if($rsa.ToXmlString($false) -cne (Get-Content "$PSScriptRoot/public.xml" -Raw).Trim()){throw 'La clave no corresponde a Aero'}
 return $rsa
}
function Get-Signature($path){
 [Convert]::ToBase64String($rsa.SignData([IO.File]::ReadAllBytes($path),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1))
}
function New-Manifest($folder,$version){
 $m=[ordered]@{schema=1;channel='stable';build="v$version";published=[DateTime]::UtcNow.ToString('o');profile=1;channelUI=$true;notes="Aero $version para Windows x64";arch='windows-x64';minBuild=10240;version=$version;files=[ordered]@{}}
 if($version){foreach($n in @('Setup.exe','Aero.exe','AeroUpdater.exe','Aero-Portable.zip')){
   $p=Join-Path $folder $n
   $m.files[$n]=[ordered]@{size=(Get-Item $p).Length;sha256=(Get-FileHash -Algorithm SHA256 $p).Hash.ToLowerInvariant();signature=(Get-Signature $p);url="https://github.com/Tylerpro09/Aero-Updates/releases/download/v$version/$n"}
 }}
 $p=Join-Path $folder 'update.json'
 Write-Utf8 $p ($m|ConvertTo-Json -Depth 8)
 Write-Utf8 "$p.sig" (Get-Signature $p)
}
function Invoke-GitHubApi($endpoint,$body){
 if($null -eq $body){$out=gh api "repos/Tylerpro09/Aero-Updates/$endpoint"}
 else{
   $tmp=[IO.Path]::GetTempFileName()
   try{
     Write-Utf8 $tmp ($body|ConvertTo-Json -Depth 12 -Compress)
     $method=if($endpoint -eq 'git/refs/heads/main'){'PATCH'}else{'POST'}
     $out=gh api "repos/Tylerpro09/Aero-Updates/$endpoint" -X $method --input $tmp
   }finally{Remove-Item -LiteralPath $tmp}
 }
 if($LASTEXITCODE){throw "Error GitHub $endpoint"}
 return ($out|ConvertFrom-Json)
}
function Set-Distribution($files,$message,$head){
 $base=Invoke-GitHubApi "git/commits/$head"
 $tree=@(foreach($path in $files.Keys){@{path=$path;mode='100644';type='blob';content=$files[$path]}})
 $new=Invoke-GitHubApi 'git/trees' @{base_tree=$base.tree.sha;tree=$tree}
 $commit=Invoke-GitHubApi 'git/commits' @{message=$message;tree=$new.sha;parents=@($head)}
 Invoke-GitHubApi 'git/refs/heads/main' @{sha=$commit.sha;force=$false}|Out-Null
}
