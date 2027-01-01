#requires -Version 7.4
param([Parameter(Mandatory)][ValidateSet('Install','Remove','Status')][string]$Action,
      [Parameter(Mandatory)][string]$AvatarRoot,
      [ValidateSet('all','parent','whale','maple')][string]$Part='all')
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $AvatarRoot).Path
$dest=Join-Path $root '.appearance'
if($Action -eq 'Install'){
    & node "$PSScriptRoot/build.mjs"
    if($LASTEXITCODE){throw 'Provider validation failed'}
    [void][IO.Directory]::CreateDirectory($dest)
}
foreach($p in $root,$dest){
    if((Test-Path -LiteralPath $p) -and ((Get-Item -Force -LiteralPath $p).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Links not allowed'}
}
foreach($key in 'parent','whale','maple'){
    if($Part -ne 'all' -and $Part -ne $key){continue}
    $name=if($key -eq 'parent'){'provider-servant.hya.json'}else{"pack-haiyue.$key.json"}
    $target=Join-Path $dest $name
    if($Action -eq 'Install'){
        $source="$PSScriptRoot/../../dist/appearance/$name"
        if($key -ne 'parent'){
            $m=Get-Content -LiteralPath "$root/haiyue.$key/avatar.json" -Raw|ConvertFrom-Json
            $binding=Get-Content -LiteralPath $source -Raw|ConvertFrom-Json
            if($m.id -cne $binding.asset -or $m.version -cne $binding.version){throw 'Install the matching asset pack first'}
        }
        $tmp=Join-Path $dest ([guid]::NewGuid().ToString('N')+'.tmp')
        [IO.File]::Copy((Resolve-Path $source).Path,$tmp)
        [IO.File]::Move($tmp,$target,$true)
    }elseif($Action -eq 'Remove' -and (Test-Path -LiteralPath $target)){Remove-Item -LiteralPath $target}
    "$key $(Test-Path -LiteralPath $target)"
}
