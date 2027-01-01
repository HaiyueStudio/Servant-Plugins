#requires -Version 7.4
param([Parameter(Mandatory)][string]$HostExe,[Parameter(Mandatory)][string]$Catalog,
      [Parameter(Mandatory)][string]$Sha256,[string]$Next,[string]$NextSha,[string]$Broken)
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
    $manager="$PSScriptRoot/adapters.ps1"
    $base="$profile/HaiyuePet/adapters"
    function Check-Command($cmd,$pattern) {
        $result=Invoke-PlayProbe $cmd
        if ($result -notmatch $pattern) {throw "$cmd failed $result"}
        $result
    }
    function Read-Active {
        (Get-Content "$base/state.json" -Raw | ConvertFrom-Json).games.pong.active
    }
    function Test-Pong {
        $played=Invoke-PlayProbe '陪我玩Pong' controller
        if (!$played.Contains('frames=12')){throw "Animation failed $played"}
        $played
    }
    & $manager Connect -Catalog $Catalog -Sha256 $Sha256
    Check-Command '陪玩列表' '暂未安装'
    Check-Command '安装游戏 pong' 'Install pong .* OK'
    $list=Invoke-PlayProbe '陪玩列表'
    if (!$list.Contains('Pong') -or $list.Contains('2048')){throw "Catalog failed $list"}
    Test-Pong
    if ($Next) {
        $first=(Read-Active)
        $beforeHash=(Get-FileHash "$base/state.json").Hash
        & $manager Connect -Catalog $Broken -Sha256 $NextSha
        Check-Command '升级游戏 pong' 'SHA256 mismatch'
        if ((Get-FileHash "$base/state.json").Hash -ne $beforeHash) {throw 'Bad download changed active release'}
        Test-Pong
        & $manager Connect -Catalog $Next -Sha256 $NextSha
        Check-Command '升级游戏 pong' 'Upgrade pong .* OK'
        $second=Read-Active
        if ($first.sha256 -eq $second.sha256 -or [version]$first.version -ge [version]$second.version) {throw 'No upgrade'}
        if (!(Select-String -LiteralPath "$base/releases/$($second.sha256)/style.css" -SimpleMatch 'delivery-test' -Quiet)) {throw 'Missing v2 content'}
        Test-Pong
        Check-Command '回退游戏 pong' 'Rollback pong .* OK'
        if ((Read-Active).sha256 -ne $first.sha256) {throw 'Wrong rollback'}
        Test-Pong
    }
    Check-Command '卸载游戏 pong' 'Uninstall pong .* OK'
    Check-Command '陪玩列表' '暂未安装'
    Check-Command '陪我玩Pong' '暂无可玩游戏'
    if (@(Get-ChildItem "$base/releases").Count) {throw 'Leftover releases'}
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
