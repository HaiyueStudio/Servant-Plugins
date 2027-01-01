#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../../Servant/target/release/haiyue-pet.exe")
$ErrorActionPreference='Stop'
$old=@($env:LOCALAPPDATA,$env:TEMP,$env:TMP)
$work=Join-Path $env:TEMP ('servant-appearance-'+[guid]::NewGuid().ToString('N'))
$root=Join-Path $work 'avatars'
try{
    $env:LOCALAPPDATA=(New-Item -ItemType Directory "$work/profile" -Force).FullName
    $env:TEMP=$env:TMP=(New-Item -ItemType Directory "$work/tmp" -Force).FullName
    Copy-Item -LiteralPath $HostExe -Destination "$work/HaiyuePet.exe"
    foreach($skin in 'whale','maple'){
        $src="$PSScriptRoot/../../avatars/$skin/content"
        Copy-Item -LiteralPath $src -Destination "$root/haiyue.$skin" -Recurse
    }
    & "$PSScriptRoot/manage.ps1" -Action Install -AvatarRoot $root
    $log=& "$work/HaiyuePet.exe" --avatar-qa appearance 2>&1 | Out-String
    $log
    if($LASTEXITCODE -or $log -notmatch 'PASS avatar' -or ([regex]::Matches($log,'P08 appearance')).Count -ne 3){throw 'Avatar runtime did not load both child bindings'}
    & "$PSScriptRoot/manage.ps1" -Action Remove -Part parent -AvatarRoot $root
    if(!(Test-Path "$root/.appearance/pack-haiyue.maple.json")){throw 'Child removed'}
    & "$PSScriptRoot/manage.ps1" -Action Install -Part parent -AvatarRoot $root
    & "$PSScriptRoot/manage.ps1" -Action Remove -Part whale -AvatarRoot $root
    if(!(Test-Path "$root/haiyue.whale/avatar.json") -or !(Test-Path "$root/.appearance/provider-servant.hya.json")){throw 'Other assets modified'}
    "PASS independent lifecycle $work"
}finally{
    $env:LOCALAPPDATA,$env:TEMP,$env:TMP=$old
}
