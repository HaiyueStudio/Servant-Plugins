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
    $null=New-Item -ItemType Directory -Path evidence/h17 -Force
    cargo test --release --locked --offline --all-targets -- --test-threads=2
    if($LASTEXITCODE){throw 'Unit tests'}
    if($Desktop){
        $fixture=(Get-Content evidence/h12-fixture.txt -Raw).Trim()
        if(!(Test-Path "$fixture/approved.db")){throw 'Run h12_racing with PET_H12_SHARE=1 to restore the donor'}
        foreach($test in 'games','dashboard'){
            cargo test --release --locked --offline --bin haiyue-pet -- --ignored --nocapture --test-threads=1 "depot::acceptance::h17::$test"
            if($LASTEXITCODE){throw "Desktop $test"}
        }
    }
    function Test-PetComparison($trial,$current,$baseline,$game){
        if($trial.rows.Count -ne 4 -or $trial.games.Count -ne 4 -or $trial.safety -notin (20..80)){throw "Invalid trial $game"}
        $wins=0
        $losses=0
        $safetyDelta=0
        $matched=$true
        foreach($pair in 0,1){
            $i=if($pair){3}else{0}
            $j=if($pair){2}else{1}
            $a=$trial.rows[$i]
            $b=$trial.rows[$j]
            if(!$trial.games[$i].Contains($current) -or !$trial.games[$j].Contains($baseline)){throw "Wrong controller $game"}
            if($game -ne 'cube' -and 4*[Math]::Min([int]$a.frames,[int]$b.frames) -lt 3*[Math]::Max([int]$a.frames,[int]$b.frames)){$matched=$false}
            $scale=[Math]::Max(1,[Math]::Max([int]$a.score,[int]$b.score))
            $perf=[Math]::Truncate(100*($a.score-$b.score)/$scale)
            $safe=[int]$a.clean-[int]$b.clean
            $safetyDelta+=$safe
            $delta=[Math]::Truncate(($perf*(100-$trial.safety)+100*$safe*$trial.safety)/100)
            if($trial.delta[$pair] -ne $delta){throw "Incorrect advantage $game"}
            if($delta -ge 10){$wins++}
            if($delta -le -10){$losses++}
        }
        $expected=if(!$matched){5}elseif($losses -eq 2 -and $safetyDelta -le 0){2}elseif($wins -eq 2 -and $safetyDelta -ge 0){1}else{3}
        if($trial.state -ne $expected){throw "Incorrect decision $game"}
        "PASS $game state=$expected pairs=$($trial.delta -join ',') safety=$($trial.safety)"
    }
    foreach($name in 'cube','paper','arena'){
        $run=Get-Content "evidence/h17/$name.json" -Raw|ConvertFrom-Json
        $a=$run.upgrade
        $b=$run.initial
        if($a.actor -ne 'whale' -or $a.id -ne "local.$name" -or $b.digest -ne $a.prior -or !$a.score.passed -or $a.score.held_after -le $a.score.held_before -or $a.score.regressions -ne 0){throw "Approval $name"}
        $new="[$($a.score.program.weights -join ', ')]"
        $base="[$($b.score.program.weights -join ', ')]"
        if($new -eq $base -or $run.before.Count -ne 2 -or !$run.before[0].Contains($base) -or !$run.before[1].Contains($base)){throw "Baseline $name"}
        Test-PetComparison $run.trial $new $base $name
        if($name -eq 'cube'){
            Test-PetComparison $run.reverse $base $new $name
            if($run.reverse.state -ne 2 -or $run.trial.state -ne 1 -or !$run.protected.Contains($new) -or !$run.nomination.Contains('1.1.0')){throw 'Automatic fallback'}
        }
    }
    foreach($image in 'profile','arena','cube','paper'){
        $bytes=[IO.File]::ReadAllBytes((Resolve-Path "evidence/h17/$image.png"))
        if($bytes.Length -lt 10000 -or [Convert]::ToHexString($bytes[0..7]) -ne '89504E470D0A1A0A'){throw "Dashboard $image"}
    }
    "PASS 23 desktop games and dashboard captures"
    if($Release){
        $rows=@(Get-Content dist/H17-SHA256.txt)
        if($rows.Count -ne 3){throw 'Expected three releases'}
        foreach($row in $rows){
            if($row -notmatch '^([0-9A-F]{64})  (Haiyue[A-Za-z-]+-0\.40\.0(?:-Windows-x64|-source)?\.zip)$'){throw 'Invalid archive'}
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
