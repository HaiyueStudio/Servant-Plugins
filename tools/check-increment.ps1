#requires -Version 7.4
# Verify an incremental play release. Do not relink frozen MSVC kit executables.
param([Parameter(Mandatory)][string]$Previous)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../capabilities/game-companion/tools/online.ps1"
$old=Confirm-Release (Get-Content -LiteralPath $Previous -Raw | ConvertFrom-Json -AsHashtable)
$before=@{}
foreach($p in $old.plugins){$before[$p.id]=$p}
$playDir="$PSScriptRoot/../capabilities/game-companion"
$target=Join-Path ([IO.Path]::GetTempPath()) ('servant-increment-'+[guid]::NewGuid().ToString('N'))
$envs=@($env:SERVANT_PREBUILT,$env:SERVANT_STAGED_PINS)
Push-Location "$PSScriptRoot/.."
try{
    $catalog=Get-Content dist/catalog.json -Raw|ConvertFrom-Json
    $frozen=0
    $changed=@()
    foreach($entry in $catalog.plugins){
        $id=$entry.id
        $was=$before[$id]
        if($entry.file -cne "$id-$($entry.version).zip" -or $id -cnotmatch '^[a-z0-9.-]+$' -or $entry.version -cnotmatch '^\d+\.\d+\.\d+$'){throw 'Bad artifact name'}
        if((Get-FileHash -LiteralPath "dist/$($entry.file)").Hash -ne $entry.sha256){throw "Digest mismatch $id"}
        if($was){
            $before.Remove($id)
            if($was.file -ceq $entry.file){
                if($was.sha256 -cne $entry.sha256){throw "Changed published bytes $id"}
                $frozen++
                continue
            }
            if([version]$entry.version -le [version]$was.version){throw "Stale $id"}
        }
        $changed+=$id
        if($id -eq 'play'){
            Push-Location $playDir
            try{
                $env:SERVANT_STAGED_PINS='full'
                & cargo build --release --locked --target-dir target --bin servant-play
                if($LASTEXITCODE -or (Get-FileHash target/release/servant-play.exe).Hash -ne (Get-FileHash dist/servant-play.exe).Hash){throw 'Stale play build'}
                $env:SERVANT_PREBUILT='1'
                & "$PSScriptRoot/pack.ps1" -OutputDir $target
            }finally{Pop-Location}
        }elseif($id -cmatch '^game\.([a-z0-9-]+)$'){
            Push-Location "games/$($Matches[1])"
            try{
                if((Get-Content package.json -Raw|ConvertFrom-Json).servant.runtime -ne 'driver'){throw "Not a standalone driver $id"}
                & "$PSScriptRoot/pack.ps1" -OutputDir $target
            }finally{Pop-Location}
        }else{throw "Unsupported change $id"}
        if((Get-FileHash "$target/$($entry.file)").Hash -ne $entry.sha256){throw "Repack mismatch $id"}
    }
    if($before.Count){throw 'Lost published packages'}
    "PASS $frozen unchanged from $($old.tag), rebuilt $changed"
}finally{
    Pop-Location
    $env:SERVANT_PREBUILT,$env:SERVANT_STAGED_PINS=$envs
}
