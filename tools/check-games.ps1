#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../Servant/dist/HaiyuePet.exe")
$ErrorActionPreference='Stop'
$dist=(Resolve-Path "$PSScriptRoot/../dist").Path
$catalog=Get-Content "$dist/catalog.json" -Raw|ConvertFrom-Json
$play=$catalog.plugins|Where-Object id -eq 'play'
$games=@($catalog.plugins|Where-Object kind -eq 'game')
$work=Join-Path ([IO.Path]::GetTempPath()) ('servant-matrix-'+[guid]::NewGuid().ToString('N'))
$exe=Join-Path $work 'HaiyuePet.exe'
if ((Get-FileHash "$dist/$($play.file)").Hash -ne $play.sha256) {throw 'Wrong extension digest'}
[IO.Compression.ZipFile]::ExtractToDirectory("$dist/$($play.file)",$work)
Copy-Item -LiteralPath $HostExe -Destination $exe
$prior=@($env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER)
$manager="$work/play/tools/adapters.ps1"
$failed=@()
try {
    "Isolated test $work"
    $env:LOCALAPPDATA=(New-Item -ItemType Directory -Path "$work/profile").FullName
    $env:WEBVIEW2_USER_DATA_FOLDER="$work/webview"
    & "$work/play/tools/register.ps1" Install
    & $manager Connect -Catalog "$dist/catalog.json" -Sha256 (Get-FileHash "$dist/catalog.json").Hash
    foreach ($g in $games) {
        if ($g.driver -eq 'local.cube') {
            $result=& $exe --extension-test play '安装游戏 rubiks-cube' 2>&1 | Out-String
            if ($LASTEXITCODE -or $result -notmatch 'Install rubiks-cube .* OK') {throw "Kit download failed $result"}
            "PASS native request $result"
        } else {& $manager Install $g.id.Substring(5)}
    }
    & $manager Verify
    $state=Get-Content "$work/profile/HaiyuePet/adapters/state.json" -Raw|ConvertFrom-Json
    $provider=$state.games.'orbital-relay'.active.sha256
    $review=& "$work/play/dist/servant-play.exe" --inspect-game "$work/profile/HaiyuePet/adapters/releases/$provider/provider" | ConvertFrom-Json
    if ($LASTEXITCODE -or $review.manifest.id -ne 'orbital.relay') {throw 'Provider review failed'}
    "PASS native provider inspection $($review.manifest.version)"
    $kits=& $exe --extension-test play '自主开发陪玩插件 列出模板' 2>&1 | Out-String
    "Kit inventory $kits"
    foreach ($g in $games) {
        if ($g.runtime -eq 'kit' -and !$kits.Contains($g.title)) {$failed+=$g.id}
        if ($g.runtime -notin 'arcade','driver') {continue}
        if ($g.runtime -eq 'driver') {
            $train=& $exe --extension-test play "训练游戏 $($g.title)" 2>&1|Out-String
            if ($LASTEXITCODE -or $train -notmatch '\d+ 局对照') {throw "Training failed $train"}
            "PASS driver training $train"
            if ([version]$play.version -ge [version]'0.48.0') {
                $report=& $exe --extension-test play "学习报告 $($g.title)" 2>&1|Out-String
                if ($LASTEXITCODE -or $report -notmatch 'PASS play active=false' -or
                    $report -notmatch '尚无有效对局' -or $report -notmatch '留出 [0-9]+ 局' -or
                    $report -notmatch '模拟训练' -or !$report.Contains($g.title)) {
                    throw "Learning report failed $report"
                }
                "PASS driver report $($g.id)"
            }
        }
        if ($g.driver -eq 'path-v1') {
            & node "$PSScriptRoot/check-turn.mjs" "$work/play/dist/capabilities/haiyue.partner"
            if ($LASTEXITCODE) {$failed+=$g.id}
            continue
        }
        $result=& $exe --extension-test play "陪我玩$($g.title)" controller 2>&1 | Out-String
        if ($LASTEXITCODE -or $result -notmatch 'PASS play active=true .*frames=12') {
            $failed+=$g.id
            "FAIL $($g.id) $result"
        } else {"PASS $($g.id) $result"}
    }
    foreach ($g in $games) {& $manager Uninstall $g.id.Substring(5)}
    if (@(Get-ChildItem "$work/profile/HaiyuePet/adapters/releases").Count) {throw 'Releases left over'}
    & "$work/play/tools/register.ps1" Uninstall
    if ($failed.Count) {throw "Failed games $failed"}
    "PASS $($games.Count) game packages installed, verified and removed"
} finally {
    $env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER=$prior
}
