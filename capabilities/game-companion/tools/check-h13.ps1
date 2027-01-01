#requires -Version 7.4
param([switch]$Desktop,[switch]$Receipts,[switch]$ReuseApprovedRace)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
$old=@{}
foreach($key in 'CARGO_HOME','RUSTUP_HOME','Path','PET_RACE_MINI','PET_WORLD_QA_SEED','PET_H12_SHARE'){
    $old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
function Test-PetKitArchive([string]$zipPath,[string]$pins){
    $zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $zipPath).Path)
    try{
        foreach($row in Get-Content -LiteralPath $pins){
            $id,$exe,$kit=$row.Split(' ')
            foreach($file in 'game-runtime.exe','kit.json'){
                $hash=if($file -eq 'game-runtime.exe'){$exe}else{$kit}
                $stream=$zip.GetEntry("game-kits/$id/$file").Open()
                try{
                    if([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) -ne $hash){
                        throw "Archive mismatch $id/$file"
                    }
                }finally{$stream.Dispose()}
            }
        }
        "PASS $zipPath kit fingerprints"
    }finally{$zip.Dispose()}
}
try{
    if($Desktop){
        if(Test-Path .tools/cargo/bin/cargo.exe){
            $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
            $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
            $env:Path="$env:CARGO_HOME\bin;$env:Path"
        }
        $env:PET_RACE_MINI='1'
        $env:PET_WORLD_QA_SEED='1'
        $env:PET_H12_SHARE='1'
        if(!$ReuseApprovedRace){
            cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 --exact depot::acceptance::h12_racing
            if($LASTEXITCODE){throw 'Race snapshot failed'}
        }
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::h13_arena depot::acceptance::desktop_arena_chat depot::acceptance::h13_receipts
        if($LASTEXITCODE){throw 'Arena lesson or desktop test failed'}
    }
    node tools/interface-map.mjs > evidence/h13-inventory.json
    if($LASTEXITCODE){throw 'Inventory failed'}
    node tools/pack-world.mjs --discover dual --verify
    if($LASTEXITCODE){throw 'Bindings do not reproduce'}
    $flags=@()
    if($Desktop -or $Receipts){$flags+='--receipt'}
    node tools/arena-probe.mjs @flags
    if($LASTEXITCODE){throw 'Arena checks failed'}
    if($Desktop -or $Receipts){
        $retained=Get-Content evidence/h13-retention.json -Raw|ConvertFrom-Json
        $receipt=Get-Content evidence/h13-arena.json -Raw|ConvertFrom-Json
        if($retained.active -ne $receipt.upgrade.digest -or $retained.cooldown -le 0 -or $retained.refused.Count -ne 2 -or $retained.result -notmatch '3/3'){throw 'Resumed training unverified'}
        "PASS persistent training and retention"
    }
    if($Receipts){
        foreach($name in 'HaiyuePet','HaiyuePetMini'){
            Test-PetKitArchive "dist/$name-0.36.0-Windows-x64.zip" 'tools/fixtures/h13-pins.txt'
        }
    }
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
