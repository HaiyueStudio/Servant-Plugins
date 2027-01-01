#requires -Version 7.4
param([Parameter(Mandatory)][string]$InputFile,[Parameter(Mandatory)][string]$OutputFile)
$ErrorActionPreference='Stop'
$key=[Security.Cryptography.CngKey]::Open('HaiyueStudio.ServantPlugins.Release.v1')
$rsa=[Security.Cryptography.RSACng]::new($key)
try {
    if ($rsa.ExportSubjectPublicKeyInfoPem().Trim() -cne (Get-Content "$PSScriptRoot/release-public.pem" -Raw).Trim()) {throw 'Incorrect release identity'}
    $payload=[IO.File]::ReadAllBytes($InputFile)
    $signature=$rsa.SignData($payload,'SHA256',[Security.Cryptography.RSASignaturePadding]::Pss)
    $record=[ordered]@{payload=[Convert]::ToBase64String($payload);signature=[Convert]::ToBase64String($signature)}
    [IO.File]::WriteAllText($OutputFile,($record|ConvertTo-Json -Compress))
} finally {$rsa.Dispose();$key.Dispose()}
