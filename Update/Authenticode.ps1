function Get-AeroPublisher {
    $id=([string]$env:AERO_CERT_THUMBPRINT).Replace(' ','')
    if($id -notmatch '^[0-9A-Fa-f]{40}$'){throw 'Configura AERO_CERT_THUMBPRINT con la huella del certificado de firma de código.'}
    $cert=Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Where-Object Thumbprint -eq $id
    if(!$cert -or !$cert.HasPrivateKey){throw 'Falta el certificado de firma con clave privada en el perfil actual.'}
    if($cert.Subject -eq $cert.Issuer -or !$cert.Verify()){throw 'La cadena de confianza del certificado no es válida.'}
    $tsa=$env:AERO_TIMESTAMP_URL
    if($tsa -notmatch '^https://[^\s]+$'){throw 'Configura AERO_TIMESTAMP_URL con la dirección HTTPS RFC 3161 de tu proveedor.'}
    $tool=Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" | Sort-Object FullName -Descending | Select-Object -First 1
    if(!$tool){throw 'Falta SignTool del SDK de Windows.'}
    [pscustomobject]@{Tool=$tool.FullName;Id=$id;Tsa=$tsa}
}
function Assert-AeroSignature($publisher,$file){
    $tool=$publisher.Tool
    & $tool verify /pa /all /tw $file
    if($LASTEXITCODE){throw "Firma no válida en $file"}
    $sig=Get-AuthenticodeSignature -LiteralPath $file
    if($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Thumbprint -ne $publisher.Id -or !$sig.TimeStamperCertificate){throw "Editor o sello de tiempo incorrecto en $file"}
}
function Add-AeroSignature($publisher,$file){
    $tool=$publisher.Tool
    & $tool sign /sha1 $publisher.Id /fd SHA256 /tr $publisher.Tsa /td SHA256 $file
    if($LASTEXITCODE){throw "Falló la firma de $file"}
    Assert-AeroSignature $publisher $file
}
