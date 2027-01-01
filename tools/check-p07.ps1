#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../Servant/dist/HaiyuePet.exe",[switch]$Online,[string]$Tag,[switch]$ExistingPlay,[switch]$Learning)
$ErrorActionPreference='Stop'
if ($Online -and $Learning) {throw 'Learning checks use local P08 fixtures only'}
$extra=@()
if ($Learning) {$extra+='--learning'}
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
Push-Location "$PSScriptRoot/.."
try {
    [void][IO.Directory]::CreateDirectory($work)
    "Isolated test $work"
    $env:LOCALAPPDATA=$work
    $env:WEBVIEW2_USER_DATA_FOLDER="$work/webview"
    Copy-Item -LiteralPath $HostExe -Destination $exe
    $label=if ($Learning){'p08-learning'}else{'p07-local'}
    if ($Online) {
        $label='p07-online'
        if($ExistingPlay){
            $label='p07-upgrade'
            & "$tools/adapters.ps1" Online -Tag $Tag
            . "$tools/online.ps1"
            $signed=Get-Content "$work/HaiyuePet/adapters/source.json" -Raw|ConvertFrom-Json -AsHashtable
            $catalog=Confirm-Release $signed.envelope
            $play=$catalog.plugins|Where-Object id -ceq 'play'
            $cache="$PWD/dist/$($play.file)"
            if((Get-FileHash $cache).Hash -ne $play.sha256){throw 'Cached play does not match online signature'}
            [IO.Compression.ZipFile]::ExtractToDirectory($cache,$work)
            & "$work/play/tools/register.ps1" Install
        }else{& "$tools/setup.ps1" -Tag $Tag}
    } else {
        $catalog=Get-Content dist/catalog.json -Raw|ConvertFrom-Json
        $p=$catalog.plugins|Where-Object id -eq 'play'
        if ((Get-FileHash "dist/$($p.file)").Hash -ne $p.sha256) {throw 'Incorrect play digest'}
        [IO.Compression.ZipFile]::ExtractToDirectory("$PWD/dist/$($p.file)",$work)
        & "$work/play/tools/register.ps1" Install
        & "$work/play/tools/adapters.ps1" Connect -Catalog dist/catalog.json -Sha256 (Get-FileHash dist/catalog.json).Hash
    }
    $active=Get-Content "$work/HaiyuePet/extensions/play.json" -Raw|ConvertFrom-Json
    $live=Join-Path (Split-Path (Split-Path $active.executable)) 'tools'
    $frozen=(Get-FileHash $active.executable).Hash
    Probe '安装游戏 dafeiyu' 'Install dafeiyu .* OK'
    Probe '陪我玩大肥鱼' 'controller' -Game
    $assist=@()
    if(!$Online -and [version]($catalog.plugins|Where-Object id -eq 'game.dafeiyu').version -ge [version]'1.1.0'){$assist=@('--assist')}
    & python -X utf8 tools/check-grid.py $active.executable "evidence/$label" @assist @extra
    if($LASTEXITCODE){throw 'Grid learning failed'}
    & node tools/check-grid.mjs $label
    if($LASTEXITCODE){throw 'Original puzzle replay failed'}
    Probe '卸载游戏 dafeiyu' 'Uninstall dafeiyu .* OK'
    Probe '安装游戏 whale-maker'  'Install whale-maker .* OK'
    & "$live/adapters.ps1" Verify
    Probe '陪我玩鲸屿制造' 'controller' -Game
    & python -X utf8 tools/check-runner.py $active.executable "evidence/$label" --explore @extra
    if ($LASTEXITCODE) {throw 'Trial ledger, game or isolation failed'}
    & ./tools/collect.ps1
    if($LASTEXITCODE){throw 'Trace failed'}
    & node tools/check-runner.mjs $label --explore
    if ($LASTEXITCODE) {throw 'Original WebGPU game failed'}
    Probe '卸载游戏 whale-maker' 'Uninstall whale-maker .* OK'
    Probe '陪玩列表' '暂未安装'
    if ((Get-FileHash $active.executable).Hash -ne $frozen -or (Get-FileHash $exe).Hash -ne $before) {throw 'Unexpected binary change'}
    & "$live/register.ps1" Uninstall
    "PASS $label $($active.version) installed, trained, played, removed"
} finally {
    Pop-Location
    $env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER=$old
}
