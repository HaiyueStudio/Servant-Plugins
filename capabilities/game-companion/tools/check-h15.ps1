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
    if($Desktop -or $Receipts){
        if(Test-Path .tools/cargo/bin/cargo.exe){
            $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
            $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
            $env:Path="$env:CARGO_HOME\bin;$env:Path"
        }
    }
    if($Desktop){
        $env:PET_RACE_MINI='1'
        $env:PET_WORLD_QA_SEED='1'
        $env:PET_H12_SHARE='1'
        if(!$ReuseApprovedRace){
            cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 --exact depot::acceptance::h12_racing
            if($LASTEXITCODE){throw 'Race snapshot failed'}
        }
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::desktop_cube_chat depot::acceptance::desktop_arena_chat depot::acceptance::desktop_paper_chat depot::acceptance::h15_
        if($LASTEXITCODE){throw 'H15 desktop'}
    }
    foreach($kind in 'dual','reversible','actuator'){
        node tools/pack-world.mjs --discover $kind --verify
        if($LASTEXITCODE){throw "Binding mismatch $kind"}
    }
    foreach($tool in 'h15-probe','long-probe'){
        node "tools/$tool.mjs"
        if($LASTEXITCODE){throw $tool}
    }
    $drafts=node tools/plan-world.mjs|ConvertFrom-Json
    if($LASTEXITCODE -or @($drafts|Where-Object status -eq 'binding-review').Count -lt 5){throw 'Draft compilation failed'}
    $world=node tools/explore-world.mjs|ConvertFrom-Json
    if($LASTEXITCODE -or @($world|Where-Object status -eq 'rejected').Count){throw 'Survey failed'}
    $world|Group-Object status|Format-Table Name,Count
    if($Receipts){
        node tools/replay-h15.mjs
        if($LASTEXITCODE){throw "Cross-game replay"}
        if(!$Desktop){
            cargo test --release --offline --locked --bin haiyue-pet -- --ignored --exact depot::acceptance::h15_receipts
            if($LASTEXITCODE){throw 'H15 receipts'}
        }
        $hashes=@(Get-Content dist/H15-SHA256.txt)
        if($hashes.Count -ne 4){throw 'Expected full, Mini, source and SDK'}
        foreach($row in $hashes){
            if($row -notmatch '^([0-9A-F]{64})  (Haiyue[A-Za-z-]+-0\.38\.0(?:-Windows-x64|-source)?\.zip)$'){throw 'Unexpected archive'}
            $expected=$Matches[1]
            $path=Join-Path dist $Matches[2]
            if((Get-FileHash -LiteralPath $path).Hash -ne $expected){throw "Archive changed $path"}
        }
        $evidence=Get-Content -Raw -LiteralPath evidence/h15-cube.json|ConvertFrom-Json
        if($evidence.versions.Count -ne 3 -or $evidence.research[0] -ne 6 -or $evidence.research[1] -ne 1170){throw 'Incomplete research trail'}
        foreach($game in $evidence.games){
            if($game -notmatch '转动 (\d+) · 校验 (\d+)' -or ([int]$Matches[1]+39) -ne [int]$Matches[2]){throw "Missing turn verification $game"}
        }
        "PASS four release SHA-256 digests, physical turns and research totals"
        foreach($name in 'HaiyuePet','HaiyuePetMini'){
            Test-PetKitArchive "dist/$name-0.38.0-Windows-x64.zip" 'tools/fixtures/h15-pins.txt'
        }
    }
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
