#requires -Version 7.4
param([switch]$Desktop,[switch]$Release)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
$old=@{}
foreach($key in 'CARGO_HOME','RUSTUP_HOME','Path','PET_WORLD_QA_SEED'){
    $old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
try {
    if(Test-Path .tools/cargo/bin/cargo.exe){
        $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
        $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    $env:PET_WORLD_QA_SEED='1'
    $null=New-Item -ItemType Directory -Path evidence/h15a -Force
    if($Desktop){
        ./tools/history-h15a.ps1
        node tools/compare-controllers.mjs
        if($LASTEXITCODE){throw 'Archived controller regression'}
        $fixture=(Get-Content evidence/h12-fixture.txt -Raw).Trim()
        if(!(Test-Path "$fixture/approved.db")){throw 'Run h12_racing with PET_H12_SHARE=1 to restore the donor'}
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::h15a_arena depot::acceptance::migration::
        if($LASTEXITCODE){throw 'Desktop migration'}
    }
    cargo test --release --offline --locked --bin haiyue-pet -- --ignored --test-threads=1 h15_receipts migration::protected_team
    if($LASTEXITCODE){throw 'Receipt verification'}
    foreach($tool in 'h15-probe','long-probe','replay-h15','replay-legacy-cube','probe-h15a'){
        node "tools/$tool.mjs"
        if($LASTEXITCODE){throw $tool}
    }
    if($Release){
        node tools/verify-h15a.mjs
        if($LASTEXITCODE){throw 'Historical receipt mismatch'}
        $rows=@(Get-Content dist/H15a-SHA256.txt)
        if($rows.Count -ne 4){throw 'Expected four releases'}
        foreach($row in $rows){
            if($row -notmatch '^([0-9A-F]{64})  (Haiyue[A-Za-z-]+-0\.38\.1(?:-Windows-x64|-source)?\.zip)$'){throw 'Invalid archive'}
            $archive=(Resolve-Path "dist/$($Matches[2])").Path
            if((Get-FileHash $archive).Hash -ne $Matches[1]){throw $archive}
            if($archive.EndsWith('-Windows-x64.zip')){
                $zip=[IO.Compression.ZipFile]::OpenRead($archive)
                try{
                    foreach($line in Get-Content src/kit-pins.txt){
                        $id,$exe,$kit=$line.Split(' ')
                        foreach($file in 'game-runtime.exe','kit.json'){
                            $expected=if($file -eq 'game-runtime.exe'){$exe}else{$kit}
                            $stream=$zip.GetEntry("game-kits/$id/$file").Open()
                            try{
                                if([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) -ne $expected){throw "Archive mismatch $id/$file"}
                            }finally{$stream.Dispose()}
                        }
                    }
                }finally{$zip.Dispose()}
            }
            "PASS $archive"
        }
    }
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
