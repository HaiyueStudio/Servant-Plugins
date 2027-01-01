#requires -Version 7.4
# Invoked by lifecycle.ps1 with the isolated QA repository, not the user's profile.
param([Parameter(Mandatory)][string]$WorkDir)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/gallery.ps1"
$repo=Join-Path $WorkDir 'repository'
$client=Join-Path $WorkDir 'HaiyuePet.exe'
$profileDir=Join-Path $WorkDir 'gallery-profile'
if((Test-Path -LiteralPath $profileDir) -or !(Split-Path -Leaf $WorkDir).StartsWith('servant-appearance-qa-')){throw 'Need fresh gallery QA directory'}
[void][IO.Directory]::CreateDirectory($profileDir)
function Assert-Gallery($Value,[string]$Message){if(!$Value){throw $Message}}
function Get-Params([string]$Key){
    $path="$repo/$Key.json"
    @{HostExe=$client;ProfileDir=$profileDir;Index=$path;IndexSha256=(Get-FileHash -LiteralPath $path).Hash}
}
function Check-Refusal([scriptblock]$Action,[string]$Pattern){
    try{& $Action|Out-Null}catch{if($_.Exception.Message -notmatch $Pattern){throw};return}
    throw "Unexpected operation success $Pattern"
}
function Save-Example($window,$name){
    if(!$env:SERVANT_QA_IMAGES){return}
    $bmp=[Drawing.Bitmap]::new($window.Width,$window.Height)
    try{
        $window.DrawToBitmap($bmp,[Drawing.Rectangle]::new(0,0,$window.Width,$window.Height))
        $bmp.Save((Join-Path $env:SERVANT_QA_IMAGES "$name.png"),[Drawing.Imaging.ImageFormat]::Png)
    }finally{$bmp.Dispose()}
}
$opts=Get-Params index
$engine=Join-Path $PSScriptRoot 'install.ps1'
$paramsWhale=@{Kind='Asset';Id='haiyue.whale'}
$sample=& $engine @opts @paramsWhale -Action Sample -Motion think
Assert-Gallery ($sample.action -ceq 'think' -and $sample.frames.Count -gt 30 -and $sample.v -eq 1) 'Missing animation'
Assert-Gallery (!(Test-Path "$profileDir/HaiyuePet/avatars.sqlite3")) 'Preview wrote to registry'
Check-Refusal {& $engine @opts @paramsWhale -Action Sample -Motion unknown} '未知动作'
foreach($label in 'corrupt','path','mismatch','tampered','missing','injected','rebound'){
    $bad=Get-Params $label
    Check-Refusal {& $engine @bad @paramsWhale -Action Sample -Motion think} 'Native appearance operation failed|Invalid avatar file|Integrity mismatch'
}
$fallback=Get-Params optional
$pat=& $engine @fallback @paramsWhale -Action Sample -Motion pat
Assert-Gallery ($pat.fallback.Count -eq 1 -and $pat.fallback[0] -ceq 'pat') 'Optional fallback not reported'
$bad=Get-Params index
$bad.IndexSha256='0'*64
Check-Refusal {Show-AppearanceGallery @bad} '索引摘要不一致'
'PASS isolated candidate preview, 7 bad snapshots, invalid motion and wrong index'
$broken=Get-Params tampered
$attempts=@{step=0}
Show-AppearanceGallery @broken -Probe {
    param($win,$state)
    $c=$win.Controls['child'].Controls
    if($attempts.step -eq 0){
        Assert-Gallery ($state.PreviewError -and !$state.Atlas -and !$c['Install'].Enabled -and $c['actor'].Enabled) 'Corrupt action retained or picker inaccessible'
        $attempts.step++
        $c['actor'].SelectedIndex=1
    }else{
        Assert-Gallery (!$state.PreviewError -and $state.Reel.id -eq 'haiyue.maple') 'Failed to recover other character'
        $win.Close()
    }
}
'PASS tampered sample recovery without leaving the gallery'
$qa=@{Step=0;Cancel=$true;Approvals=0;Timeout=[Diagnostics.Stopwatch]::StartNew()}
$intent={
    param($message,$command,$kind)
    if($qa.Cancel){$qa.Cancel=$false;return $false}
    if($command -eq 'Wear'){Assert-Gallery ($message.Contains('记忆')) 'Wear consent missing'}
    $qa.Approvals++
    $true
}
Show-AppearanceGallery @opts -ConfirmIntent $intent -Probe {
    param($win,$state)
    if($qa.Timeout.Elapsed.TotalSeconds -gt 90){throw 'Gallery timeout'}
    $c=$win.Controls['child'].Controls
    $p=$win.Controls['parent'].Controls
    $s=$win.Controls['stage'].Controls
    $step=$qa.Step
    if($state.Reel -and $state.Clock.IsRunning -and $state.Frame -lt 3){return}
    $qa.Step++
    switch($step){
        0 {
            Assert-Gallery ($state.PreviewMode -eq 'Sample' -and !$c['Install'].Enabled -and $p['Install'].Enabled) 'Missing parent dependency'
            $p['Install'].PerformClick()
            Assert-Gallery (!$state.Busy -and !$qa.Cancel) 'Ignored cancellation'
            $p['Install'].PerformClick()
        }
        1 {
            Assert-Gallery ($c['Install'].Enabled -and !$p['Install'].Enabled) 'Cannot install child'
            $c['Install'].PerformClick()
        }
        2 {
            Assert-Gallery ($state.PreviewMode -eq 'Preview' -and !$c['wear'].Enabled) 'Bad initial state'
            $s['motion'].SelectedItem='思考'
        }
        3 {
            Assert-Gallery ($state.Reel.png -eq $null -and $state.Reel.duration -eq $sample.duration) 'Candidate and installed timing mismatch'
            $s['play'].PerformClick()
            Assert-Gallery (!$state.Clock.IsRunning) 'Pause failed'
            Save-Example $win 'gallery-whale'
            $s['play'].PerformClick()
            Assert-Gallery $state.Clock.IsRunning 'Play failed'
            $c['actor'].SelectedIndex=1
        }
        4 {
            Assert-Gallery ($state.Reel.id -eq 'haiyue.maple' -and $state.PreviewMode -eq 'Sample') 'Missing bundled second character'
            $c['Install'].PerformClick()
        }
        5 { $s['motion'].SelectedItem='打字' }
        6 {
            Assert-Gallery ($state.Reel.action -ceq 'typing' -and $state.Reel.id -ceq 'haiyue.maple') 'Maple typing missing'
            Save-Example $win 'gallery-maple'
            $p['Disable'].PerformClick()
        }
        7 {
            Assert-Gallery (!$state.Atlas -and $c['state'].Text -eq '父插件已停用' -and !$s['play'].Enabled) 'Stale preview on disabled parent'
            $p['Disable'].PerformClick()
        }
        8 { $c['Disable'].PerformClick() }
        9 {
            Assert-Gallery (!$state.Atlas -and $c['state'].Text -eq '已停用') 'Child pause failed'
            $c['Disable'].PerformClick()
        }
        10 { $p['Remove'].PerformClick() }
        11 {
            Assert-Gallery (!$state.Atlas -and $c['state'].Text -eq '缺少父插件' -and $state.Registry.assets.Count -eq 2) 'Removed dependent child'
            $p['Install'].PerformClick()
        }
        12 { Assert-Gallery $state.Atlas 'Unresolved dependency';$win.Close() }
    }
}
Assert-Gallery ($qa.Step -eq 13 -and $qa.Approvals -eq 9) "Incomplete gallery run $($qa.Step), $($qa.Approvals)"
'PASS gallery buttons, cancel, two installs, pause/resume, selected clip, dependency removal and recovery'
$before=& $engine @opts -Action Status
$changed=& $engine @opts @paramsWhale -Action Disable -ExpectedRevision $before.revision
Check-Refusal {& $engine @opts @paramsWhale -Action Remove -ExpectedRevision $before.revision} '形象状态已变化'
Check-Refusal {& $engine @opts @paramsWhale -Action Preview} '已停用'
$restored=& $engine @opts @paramsWhale -Action Enable -ExpectedRevision $changed.revision
Assert-Gallery ($before.revision -ceq $restored.revision) 'Stale removal changed registry'
'PASS stale removal declined, disabled preview blocked, optional action fallback distinguished'
$db="$profileDir/HaiyuePet/avatars.sqlite3"
& python -X utf8 "$PSScriptRoot/actors.py" $db seed
if($LASTEXITCODE){throw 'Could not seed QA profiles'}
$qa.Step=0
$qa.Timeout.Restart()
$new=Get-Params child
Show-AppearanceGallery @new -ConfirmIntent $intent -Probe {
    param($win,$state)
    $c=$win.Controls['child'].Controls
    $step=$qa.Step
    $qa.Step++
    switch($step){
        0 { Assert-Gallery ($c['Install'].Text -eq '升级') 'Upgrade disabled'; $c['Install'].PerformClick() }
        1 { Assert-Gallery ($state.Reel.version -eq '1.0.1' -and $c['Rollback'].Enabled) 'Upgrade failed';$c['Rollback'].PerformClick() }
        2 { Assert-Gallery ($state.Reel.version -eq '1.0.0' -and !$c['Rollback'].Enabled) 'Rollback failed';$c['actor'].SelectedIndex=1 }
        3 { Assert-Gallery $c['wear'].Enabled 'Wear disabled';$c['wear'].PerformClick() }
        4 {
            Assert-Gallery ($state.Registry.current.actor -eq 'whale' -and $state.Registry.current.skin -eq 'haiyue.maple') 'Scope changed'
            $c['Remove'].PerformClick()
        }
        5 {
            Assert-Gallery ($state.Registry.assets.Count -eq 1 -and $state.Registry.current.skin -eq 'haiyue.maple') 'Lost outfit reference'
            $c['Install'].PerformClick()
        }
        6 {
            Assert-Gallery ($state.Registry.current.actor -eq 'whale' -and $state.Reel.id -eq 'haiyue.maple' -and !$c['wear'].Enabled) 'Reinstall changed active profile'
            $win.Close()
        }
    }
}
Assert-Gallery ($qa.Step -eq 7) 'Missing profile test'
Check-Refusal {& $engine @opts @paramsWhale -Action Wear -Actor maple -Outfit haiyue.maple} '穿戴已变化'
Check-Refusal {& $engine @opts @paramsWhale -Action Wear -Actor whale -Outfit haiyue.whale} '穿戴已变化'
$status=& $engine @opts @paramsWhale -Action Wear -Actor whale -Outfit haiyue.maple
Assert-Gallery ($status.current.skin -eq 'haiyue.whale') 'Failed to restore original appearance'
& python -X utf8 "$PSScriptRoot/actors.py" $db verify
if($LASTEXITCODE){throw 'Unexpected actor mutation'}
'PASS UI upgrade/rollback, outfit change, remove, restore, stale role and obsolete outfit declined'
