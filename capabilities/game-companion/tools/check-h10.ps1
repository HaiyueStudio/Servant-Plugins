#requires -Version 7.4
param([switch]$Desktop,[switch]$Codex,[switch]$Receipts)
$ErrorActionPreference='Stop'
if($Codex -and !$Desktop){throw '-Codex requires -Desktop'}
Push-Location "$PSScriptRoot/.."
$old=@{}
foreach($key in 'CARGO_HOME','RUSTUP_HOME','Path','PET_WORLD_QA_SEED','PET_INK_CODEX'){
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
    node tools/check-world.mjs
    if($LASTEXITCODE){throw 'World contract failed'}
    if($Desktop){
        if(Test-Path .tools/cargo/bin/cargo.exe){
            $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
            $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
            $env:Path="$env:CARGO_HOME\bin;$env:Path"
        }
        $env:PET_INK_CODEX=if($Codex){'1'}else{'0'}
        $env:PET_WORLD_QA_SEED='1'
        cargo test --release --locked --offline --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::h10:: depot::acceptance::desktop_ink_chat depot::acceptance::desktop_strike_chat depot::acceptance::desktop_maze_chat
        if($LASTEXITCODE){throw 'Desktop integration failed'}
    }
    if($Desktop -or $Receipts){node tools/check-h10.mjs --receipt}else{node tools/check-h10.mjs}
    if($LASTEXITCODE){throw 'H10 controller or receipt error'}
    if($Receipts){
        foreach($name in 'HaiyuePet','HaiyuePetMini'){
            Test-PetKitArchive "dist/$name-0.33.0-Windows-x64.zip" 'tools/fixtures/h10-pins.txt'
        }
        $prior='dist/HaiyuePet-0.32.0-Windows-x64.zip'
        if(Test-Path -LiteralPath $prior){Test-PetKitArchive $prior 'src/kit-legacy.txt'}
    }
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
