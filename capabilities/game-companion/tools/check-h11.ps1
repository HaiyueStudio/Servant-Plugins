#requires -Version 7.4
param([switch]$Desktop,[switch]$Receipts)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
$old=@{}
foreach($key in 'CARGO_HOME','RUSTUP_HOME','Path','PET_RACE_MINI','PET_WORLD_QA_SEED'){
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
    node tools/check-race.mjs
    if($LASTEXITCODE){throw 'race controller check failed'}
    node tools/check-world.mjs
    if($LASTEXITCODE){throw 'world regression'}
    node tools/check-h10.mjs
    if($LASTEXITCODE){throw 'pinball regression'}
    if($Desktop){
        if(Test-Path .tools/cargo/bin/cargo.exe){
            $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
            $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
            $env:Path="$env:CARGO_HOME\bin;$env:Path"
        }
        $env:PET_RACE_MINI='1'
        $env:PET_WORLD_QA_SEED='1'
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::desktop_race_chat
        if($LASTEXITCODE){throw 'Desktop checks failed'}
    }
    if($Receipts){
        node tools/check-race.mjs --receipt
        if($LASTEXITCODE){throw 'Cannot reproduce paired trials'}
        $r=Get-Content evidence/h11-race.json -Raw|ConvertFrom-Json
        if($r.upgrade.score.regressions -ne 0 -or $r.upgrade.development.calibration.wins -lt 8 -or $r.upgrade.score.held_after -le $r.upgrade.score.held_before -or $r.upgrade.version -ne '1.1.0' -or $r.games.Count -ne 4 -or $r.rejection -notmatch '退步'){throw 'Incomplete race receipt'}
        foreach($game in $r.games){
            if($game -notmatch '撞墙 0 · 耐久 100' -or $game -notmatch '玩家 [1-9]'){throw "Bad play receipt $game"}
        }
        if($r.games[3] -notmatch '赛程 100\d{3}' -or $r.games[3] -notmatch '加速带 15'){throw 'Three laps required'}
        "PASS learning, handoff, three laps and rejection"
    }
    if($Receipts){
        foreach($name in 'HaiyuePet','HaiyuePetMini'){
            Test-PetKitArchive "dist/$name-0.34.0-Windows-x64.zip" 'tools/fixtures/h11-pins.txt'
        }
    }
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
