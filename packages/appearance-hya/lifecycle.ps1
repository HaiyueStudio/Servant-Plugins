#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../../Servant/target/release/haiyue-pet.exe",[switch]$KeepFixture)
$ErrorActionPreference='Stop'
$old=@($env:LOCALAPPDATA,$env:TEMP,$env:TMP)
$base=[IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())
$work=[IO.Directory]::CreateTempSubdirectory('servant-appearance-qa-').FullName
$repo=Join-Path $work 'repository'
$client=Join-Path $work 'HaiyuePet.exe'
$profile=[IO.Directory]::CreateDirectory("$work/profile").FullName
function Invoke-Module([string]$Action,[string]$Target='whale',[string]$Candidate='index',[switch]$BadHash){
    $kind=if($Target -eq 'parent'){'Provider'}else{'Asset'}
    $id=if($Target -eq 'parent'){'servant.hya'}else{"haiyue.$Target"}
    $index="$repo/$Candidate.json"
    $pin=if($BadHash){'0'*64}else{(Get-FileHash -LiteralPath $index).Hash}
    & "$PSScriptRoot/install.ps1" -ProfileDir $profile -HostExe $client -Action $Action -Kind $kind -Id $id -Index $index -IndexSha256 $pin
}
function Assert-Refused([scriptblock]$Run,[string]$Pattern){
    try{& $Run|Out-Null}catch{
        if($_.Exception.Message -notmatch $Pattern){throw}
        return
    }
    throw "Operation unexpectedly accepted. Expected $Pattern"
}
function Assert-Asset($Result,[string]$Child,[string]$Expected,[string]$Version='1.0.0'){
    $asset=$Result.assets|Where-Object id -CEQ "haiyue.$Child"
    if(!$asset -or $asset.version -cne $Version -or $asset.state -cne $Expected -or $asset.provider -cne 'servant.hya'){
        throw "Unexpected asset record $($asset|ConvertTo-Json -Compress)"
    }
}
try{
    $env:LOCALAPPDATA=$profile
    $env:TEMP=$env:TMP=[IO.Directory]::CreateDirectory("$work/tmp").FullName
    Copy-Item -LiteralPath $HostExe -Destination $client
    & "$PSScriptRoot/pack.ps1" -OutputDir $repo|Out-Null
    & python -X utf8 "$PSScriptRoot/fixtures.py" $repo
    if($LASTEXITCODE){throw 'Candidate preparation failed'}
    & "$PSScriptRoot/gallery-check.ps1" -WorkDir $work
    Assert-Refused {Invoke-Module Install whale} '插件快照'
    if((Invoke-Module Status).assets.Count){throw 'Partial installation'}
    Assert-Refused {Invoke-Module Install parent -BadHash} 'Integrity mismatch'
    $state=Invoke-Module Install parent
    if($state.providers.Count -ne 1 -or $state.assets.Count){throw 'Parent imported children'}
    $state=Invoke-Module Install whale
    Assert-Asset $state whale ready
    if($state.assets.Count -ne 1){throw 'Unexpected implicit asset'}
    $state=Invoke-Module Install maple
    Assert-Asset $state maple ready
    "PASS independent parent and two child imports"
    $state=Invoke-Module Install parent parent
    if($state.providers[0].version -ne '1.1.1' -or !$state.providers[0].previous){throw 'Missing parent backup'}
    Assert-Refused {Invoke-Module Install parent parent-major} '不兼容'
    $state=Invoke-Module Status
    if($state.providers[0].version -ne '1.1.1' -or !$state.providers[0].previous){throw 'Incompatible provider changed installed state'}
    $state=Invoke-Module Rollback parent
    if($state.providers[0].version -ne '1.1.0' -or $state.providers[0].previous){throw 'Bad parent rollback'}
    "PASS parent upgrade, incompatible major blocked, rollback"
    $state=Invoke-Module Install whale child
    Assert-Asset $state whale ready '1.0.1'
    Assert-Asset $state maple ready
    Assert-Refused {Invoke-Module Install whale} '更高的素材版本'
    foreach($key in 'corrupt','mismatch','injected','tampered','path','missing','rebound'){
        $pattern=switch($key){
            'path' {'Invalid avatar file'}
            'tampered' {'Integrity mismatch'}
            'mismatch' {'绑定不一致'}
            'injected' {'unknown field'}
            'rebound' {'不兼容'}
            default {'Native appearance operation failed'}
        }
        Assert-Refused {Invoke-Module Install whale $key} $pattern
    }
    $state=Invoke-Module Install whale child
    Assert-Asset $state whale ready '1.0.1'
    if(!($state.assets|Where-Object id -CEQ 'haiyue.whale').previous){throw 'Invalid upgrade lost previous slot'}
    Assert-Asset (Invoke-Module Rollback whale) whale ready
    Assert-Refused {Invoke-Module Rollback whale} 'Native appearance operation failed'
    "PASS child upgrade, 7 invalid candidates, downgrade refusal and rollback"
    $state=Invoke-Module Disable parent
    Assert-Asset $state whale paused
    Assert-Asset $state maple paused
    Assert-Asset (Invoke-Module Enable parent) whale ready
    $state=Invoke-Module Disable maple
    Assert-Asset $state maple disabled
    Assert-Asset $state whale ready
    Assert-Asset (Invoke-Module Enable maple) maple ready
    $state=Invoke-Module Remove parent
    Assert-Asset $state whale waiting
    Assert-Asset $state maple waiting
    Assert-Asset (Invoke-Module Install parent) whale ready
    $state=Invoke-Module Remove whale
    if($state.assets.Count -ne 1){throw 'Asset retained'}
    Assert-Asset $state maple ready
    Assert-Asset (Invoke-Module Install whale) whale ready
    "PASS independent pause, uninstall and reinstall"
    if(Get-ChildItem -LiteralPath $env:TEMP -Directory -Filter 'servant-hya-stage-*'){throw 'Leaked staging directory'}
    $probe=[IO.Directory]::CreateDirectory("$env:TEMP/pet-avatar-fixture").FullName
    [IO.File]::WriteAllText("$probe/fixture",'offline-avatar-only')
    Copy-Item -LiteralPath "$profile/HaiyuePet/avatars.sqlite3" -Destination "$probe/avatars.sqlite3"
    if(Test-Path -LiteralPath "$work/avatars"){throw 'Unexpected loose source'}
    $log=& $client --avatar-qa managed 2>&1|Out-String
    $log
    if($LASTEXITCODE -or $log -notmatch 'PASS managed parent' -or $log -notmatch 'PASS avatar gpu='){throw 'Native lifecycle test failed'}
}finally{
    $env:LOCALAPPDATA,$env:TEMP,$env:TMP=$old
    if($KeepFixture){"Fixture $work"}
    else{
        $real=(Resolve-Path -LiteralPath $work).Path
        if($real -eq $work -and [IO.Path]::GetDirectoryName($real) -eq $base -and
            [IO.Path]::GetFileName($real).StartsWith('servant-appearance-qa-') -and
            !((Get-Item -Force -LiteralPath $real).Attributes -band [IO.FileAttributes]::ReparsePoint)){
            Remove-Item -LiteralPath $real -Recurse -Force
        }
    }
}
