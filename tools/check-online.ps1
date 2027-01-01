#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../Servant/dist/HaiyuePet.exe",[string]$Evidence)
$ErrorActionPreference='Stop'
$tools=(Resolve-Path "$PSScriptRoot/../capabilities/game-companion/tools").Path
$work=Join-Path ([IO.Path]::GetTempPath()) ('servant-online-'+[guid]::NewGuid().ToString('N'))
$old=@($env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER)
$exe=Join-Path $work 'HaiyuePet.exe'
$before=(Get-FileHash $HostExe).Hash
function Probe([string]$cmd,[string]$expect,[switch]$Game) {
    $params=@('--extension-test','play',$cmd)
    if ($Game) {$params+='controller'}
    $result=& $exe @params 2>&1|Out-String
    if ($LASTEXITCODE -or $result -notmatch $expect -or ($Game -and $result -notmatch 'active=true .*frames=12')) {throw "Probe $cmd failed $result"}
    $result.Trim()
}
function Read-Slot {
    (Get-Content "$work/HaiyuePet/adapters/state.json" -Raw|ConvertFrom-Json).games.pong
}
try {
    [void][IO.Directory]::CreateDirectory($work)
    "Isolated test $work"
    $env:LOCALAPPDATA=$work
    $env:WEBVIEW2_USER_DATA_FOLDER="$work/webview"
    Copy-Item -LiteralPath $HostExe -Destination $exe
    & "$tools/setup.ps1" -Tag plugins-v0.42.0
    & pwsh -NoProfile -STA -File "$tools/center.ps1" -Smoke "$work/center.png" -Exercise
    if ($LASTEXITCODE -or (Read-Slot).active.version -ne '1.0.0') {throw 'Cannot install Pong via WPF'}
    Probe '陪我玩Pong' 'Pong' -Game
    $first=(Read-Slot).active.sha256
    & "$tools/setup.ps1"
    $active=Get-Content "$work/HaiyuePet/extensions/play.json" -Raw|ConvertFrom-Json
    if ([version]$active.version -lt [version]'0.43.0') {throw 'Missing P04'}
    $dist=Split-Path $active.executable
    $live=Join-Path (Split-Path $dist) 'tools'
    $mgr="$live/adapters.ps1"
    $frozen=(Get-FileHash $active.executable).Hash
    & "$live/setup.ps1" -Rollback
    Probe '陪我玩Pong' 'Pong' -Game
    & "$live/setup.ps1" -Rollback
    Probe '开启自动更新' 'EnableAuto OK'
    & $mgr Auto -Scheduled
    $new=Read-Slot
    if ([version]$new.active.version -le [version]'1.0.0' -or $new.previous.sha256 -ne $first) {throw 'Unsuccessful automatic upgrade'}
    "PASS scheduled upgrade to $($new.active.version)"
    Probe '陪我玩Pong' 'Pong' -Game
    Probe '回退游戏 pong' 'Rollback pong 1.0.0 OK'
    Probe '陪我玩Pong' 'Pong' -Game
    & $mgr Auto
    if ((Read-Slot).active.sha256 -ne $first -or !(Read-Slot).hold) {throw 'Rollback hold lost'}
    'PASS automatic updates respect rollback'
    Probe '升级游戏 pong' 'Upgrade pong .* OK'
    Probe '安装游戏 tide-rescue' 'Install tide-rescue .* OK'
    Probe '训练游戏 潮汐救援' '已采用'
    Probe '陪我玩潮汐救援' '已载入训练策略' -Game
    & "$live/setup.ps1" -Cached -Id haiyue.swordsman -HostExe $exe
    if (!(Test-Path "$work/avatars/haiyue.swordsman/avatar.json")) {throw 'Avatar missing'}
    "PASS signed avatar download"
    & $mgr Verify
    if ($Evidence) {
        & pwsh -NoProfile -STA -File "$live/center.ps1" -Smoke $Evidence
        if ($LASTEXITCODE -or !(Test-Path $Evidence)) {throw 'Missing center preview'}
    }
    Probe '卸载游戏 tide-rescue' 'Uninstall tide-rescue .* OK'
    Probe '卸载游戏 pong' 'Uninstall pong .* OK'
    Probe '陪玩列表' '暂未安装'
    if (@(Get-ChildItem "$work/HaiyuePet/adapters/releases").Count) {throw 'Game releases left behind'}
    if ((Get-FileHash $active.executable).Hash -ne $frozen -or (Get-FileHash $exe).Hash -ne $before) {throw 'Unexpected binary change'}
    & "$live/register.ps1" Uninstall
    'PASS private GitHub Releases, signature checks, WPF installation, upgrade, rollback, sandbox, training, uninstall'
} finally {$env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER=$old}
