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
    $null=New-Item -ItemType Directory -Path evidence/h18 -Force
    cargo test --release --locked --offline --all-targets -- --test-threads=2
    if($LASTEXITCODE){throw 'Unit tests'}
    if($Desktop){
        $fixture=(Get-Content evidence/h12-fixture.txt -Raw).Trim()
        if(!(Test-Path "$fixture/approved.db")){throw 'Run h12_racing with PET_H12_SHARE=1 to restore the donor'}
        foreach($test in 'games','extend','dashboard'){
            cargo test --release --locked --offline --bin haiyue-pet -- --ignored --nocapture --test-threads=1 "depot::acceptance::h18::$test"
            if($LASTEXITCODE){throw "Desktop $test"}
        }
    }
    foreach($name in 'arena','cube','paper'){
        $run=Get-Content "evidence/h18/$name.json" -Raw|ConvertFrom-Json -Depth 100
        $a=$run.upgrade
        $b=$run.initial
        if($a.actor -ne 'whale' -or $a.id -ne "local.$name" -or $b.digest -ne $a.prior -or !$a.score.passed -or $a.score.held_after -le $a.score.held_before -or $a.score.regressions -ne 0){throw "Approval $name"}
        $new="[$($a.score.program.weights -join ', ')]"
        $base="[$($b.score.program.weights -join ', ')]"
        if($new -eq $base -or $run.before.Count -ne 2 -or !$run.before[0].Contains($base) -or !$run.before[1].Contains($base)){throw "Baseline $name"}
        if($run.rows.Count -ne 14 -or $run.games.Count -ne 12 -or $run.blocks.Count -ne 3 -or $run.axes.n -ne 2 -or $run.after.n -ne 14 -or !$run.prompt -or !$run.reply){throw "Missing evidence $name"}
        if($run.after.preference -ne $(if($name -eq 'paper'){3}else{2})){throw "Preference $name"}
        if($name -eq 'cube' -and $a.score.tried -ne 4){throw 'Personal search - cube'}
        if($name -eq 'paper'){
            if(!$run.search.Count -or $run.search[0].input.signal.weights[1] -notin 2,4,6,8,10,12){throw 'Missing personal paper plan'}
            if($a.score.tried -eq 15){
                if($run.search.Count -lt 2 -or $run.search[-1].input.signal.weights[1] -ne 0 -or !$run.search[0].message.Contains('未提交')){throw 'Control must follow rejection'}
            }elseif($a.score.tried -ne 18){throw 'Paper search'}
        }
        if(!$run.conclusion){throw "Missing conclusion $name"}
        $safety=$run.blocks[0].safety
        $win=0
        $loss=0
        $safe=0
        foreach($block in 0..2){
            $trial=$run.blocks[$block]
            if($trial.safety -ne $safety -or $safety -notin 20..80 -or $trial.metrics.pairs.Count -ne 2*($block+1)){throw "Continuity $name"}
            if($block -lt 2 -and $trial.state -ne 0){throw "Early decision $name"}
            foreach($offset in 0..3){
                $pos=$block*4+$offset
                $current=$offset -in 0,3
                $source=if($current){$a.digest}else{$b.digest}
                $w=if($current){$new}else{$base}
                $row=$run.rows[2+$pos]
                if($row.source -ne $source -or !$run.games[$pos].Contains($w) -or $row.human -lt 1 -or $row.frames -lt 60){throw "Assignment $name $pos"}
            }
            foreach($pair in 0,1){
                $i=if($pair){3}else{0}
                $j=if($pair){2}else{1}
                $x=$run.rows[2+$block*4+$i]
                $y=$run.rows[2+$block*4+$j]
                if($name -ne 'cube' -and 4*[Math]::Min([int]$x.frames,[int]$y.frames) -lt 3*[Math]::Max([int]$x.frames,[int]$y.frames)){throw "Exposure $name"}
                if($name -ne 'cube'){
                    $hx=[Math]::Truncate(100*$x.human/($x.frames+$x.human))
                    $hy=[Math]::Truncate(100*$y.human/($y.frames+$y.human))
                    if([Math]::Abs($hx-$hy) -gt 20){throw "Participation $name"}
                }
                $scale=[Math]::Max(1,[Math]::Max([int]$x.score,[int]$y.score))
                $perf=[Math]::Truncate(100*($x.score-$y.score)/$scale)
                $diff=[int]$x.clean-[int]$y.clean
                $safe+=$diff
                $delta=[Math]::Truncate(($perf*(100-$safety)+100*$diff*$safety)/100)
                $p=$trial.metrics.pairs[$block*2+$pair]
                if($p.delta -ne $delta -or $p.safety -ne $diff){throw "Incorrect advantage $name"}
                if($delta -ge 10){$win++}
                if($delta -le -10){$loss++}
            }
        }
        # At n=6, only 6 wins put the Wilson lower endpoint above one half.
        $expected=if($win -eq 6 -and $safe -ge 0){1}elseif($loss -eq 6 -and $safe -le 0){2}else{3}
        if($run.blocks[2].state -ne $expected){throw "Decision $name"}
        "PASS $name $base -> $new W=$win L=$loss state=$expected"
    }
    foreach($image in 'profile','arena','cube','paper'){
        $bytes=[IO.File]::ReadAllBytes((Resolve-Path "evidence/h18/$image.png"))
        if($bytes.Length -lt 10000 -or [Convert]::ToHexString($bytes[0..7]) -ne '89504E470D0A1A0A'){throw "Dashboard $image"}
    }
    "PASS 42 desktop games and dashboard captures"
    if($Release){
        $rows=@(Get-Content dist/H18-SHA256.txt)
        if($rows.Count -ne 3){throw 'Expected three releases'}
        foreach($row in $rows){
            if($row -notmatch '^([0-9A-F]{64})  (Haiyue[A-Za-z-]+-0\.41\.0(?:-Windows-x64|-source)?\.zip)$'){throw 'Invalid archive'}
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
