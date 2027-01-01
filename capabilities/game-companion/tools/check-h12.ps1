#requires -Version 7.4
param([switch]$Desktop,[switch]$Receipts,[switch]$RebuildBindings)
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
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 --exact depot::acceptance::h12_racing
        if($LASTEXITCODE){throw 'Race course failed'}
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::h12_blade depot::acceptance::h12_preferences depot::acceptance::h12_receipts depot::acceptance::desktop_fruit_chat
        if($LASTEXITCODE){throw 'Transfer, desktop or host checks failed'}
    }
    node tools/check-hooks.mjs
    if($LASTEXITCODE){throw 'Hook checks failed'}
    if($RebuildBindings){
        foreach($game in 'neon-circuit','fruit-ninja'){
            node tools/pack-world.mjs $game --verify
            if($LASTEXITCODE){throw "Binding mismatch $game"}
        }
    }
    $flags=@()
    if($Desktop -or $Receipts){$flags+='--receipt'}
    node tools/course-probe.mjs @flags
    if($LASTEXITCODE){throw 'Race course validation failed'}
    node tools/blade-probe.mjs @flags
    if($LASTEXITCODE){throw 'Blade controller check failed'}
    if($Desktop -or $Receipts){
        node tools/check-h12-proof.mjs
        if($LASTEXITCODE){throw 'Publication and gameplay records disagree'}
        node tools/check-transfer.mjs | Select-Object -First 8 -Wait
        if($LASTEXITCODE){throw 'Additional transfer comparison failed'}
    }
    if($Receipts){
        foreach($name in 'HaiyuePet','HaiyuePetMini'){
            Test-PetKitArchive "dist/$name-0.35.0-Windows-x64.zip" 'tools/fixtures/h12-pins.txt'
        }
    }
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
