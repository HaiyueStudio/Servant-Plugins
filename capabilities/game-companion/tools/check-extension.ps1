#requires -Version 7.4
param([Parameter(Mandatory)][string]$HostExe)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$exe=(Resolve-Path -LiteralPath $HostExe).Path
$before=(Get-FileHash -LiteralPath $exe).Hash
$oldLocal=$env:LOCALAPPDATA
$oldWebView=$env:WEBVIEW2_USER_DATA_FOLDER
$profile=Join-Path ([IO.Path]::GetTempPath()) ('servant-play-check-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $profile|Out-Null
$env:LOCALAPPDATA=$profile
$env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $profile 'webview'
function Assert-PlayAbsent {
    $null=& $exe --extension-test play 2>&1 | Out-String
    if ($LASTEXITCODE -eq 0) {throw 'Extension unexpectedly active'}
}
function Invoke-PlayProbe {
    $out=& $exe --extension-test play @args 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0 -or !$out.Contains('PASS play')) {throw "probe failed $out"}
    $out
}
try {
    Write-Output "Isolated profile $profile"
    Assert-PlayAbsent
    & "$PSScriptRoot/register.ps1" Install
    $list=Invoke-PlayProbe '陪玩列表'
    if (!$list.Contains('Pong') -or !$list.Contains('2048')){throw "Catalog failed $list"}
    $played=Invoke-PlayProbe '陪我玩Pong' controller
    if (!$played.Contains('frames=12')){throw "Animation failed $played"}
    Write-Output $played
    & "$PSScriptRoot/register.ps1" Disable
    Assert-PlayAbsent
    & "$PSScriptRoot/register.ps1" Enable
    Invoke-PlayProbe
    $registration=Join-Path $profile 'HaiyuePet/extensions/play.json'
    $entry=Get-Content -LiteralPath $registration -Raw|ConvertFrom-Json
    $entry.sha256='0'*64
    [IO.File]::WriteAllText($registration,($entry|ConvertTo-Json -Compress))
    Assert-PlayAbsent
    & "$PSScriptRoot/register.ps1" Uninstall
    Assert-PlayAbsent
    if ($before -ne (Get-FileHash -LiteralPath $exe).Hash){throw 'Host modified'}
    if (Test-Path -LiteralPath "$profile/HaiyuePet/memory.sqlite3"){throw 'Host DB accessed'}
    Write-Output 'PASS install, catalog, interactive session, disable, enable, digest rejection, uninstall. Host unchanged.'
} finally {
    $env:LOCALAPPDATA=$oldLocal
    $env:WEBVIEW2_USER_DATA_FOLDER=$oldWebView
}
