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
    $null=New-Item -ItemType Directory -Path evidence/h16 -Force
    cargo test --release --locked --offline --all-targets -- --test-threads=2
    if($LASTEXITCODE){throw 'Unit tests'}
    if($Desktop){
        if(!(Test-Path 'target/h15a-history/H15/paper/game-runtime.exe')){./tools/history-h15a.ps1}
        $fixture=(Get-Content evidence/h12-fixture.txt -Raw).Trim()
        if(!(Test-Path "$fixture/approved.db")){throw 'Run h12_racing with PET_H12_SHARE=1 to restore the donor'}
        cargo test --release --offline --locked --bin haiyue-pet -- --ignored --nocapture --test-threads=1 depot::acceptance::h16::
        if($LASTEXITCODE){throw 'Desktop tests'}
    }
    $c=Get-Content evidence/h16/cube.json -Raw|ConvertFrom-Json
    $p=Get-Content evidence/h16/paper.json -Raw|ConvertFrom-Json
    $a=Get-Content evidence/h16/arena.json -Raw|ConvertFrom-Json
    if(!$c.current.Contains('[12, 3, 8]') -or !$c.borrowed.Contains('[10, 1, 8]') -or !$c.maple.Contains('[6, 1, 0]') -or !$c.restored.Contains('[6, 1, 0]') -or !$c.summary.Contains('跨版本累计 3 局')){throw 'Cube archive'}
    if(!$p.current.Contains('[2, 11, 0]') -or !$p.borrowed.Contains('[1, 0, 12]') -or !$p.history.Contains('需改进 1')){throw 'Pinball source'}
    $d=$a.ticket.development
    if(!$a.paused.Contains('连续两局好评') -or $d.feedbackRevision -lt 4 -or $d.calibration.persona -ne 2 -or !$a.summary.Contains('今日研究 2/3') -or !$a.ticket.score.passed -or $a.ticket.score.held_after -le $a.ticket.score.held_before){throw 'Feedback retraining'}
    if(!$a.learned.Contains("[$($a.ticket.score.program.weights -join ', ')]")){throw 'Deployed weights'}
    foreach($name in 'hold','team'){
        $pairs=$d.calibration.$name
        $team=$name -eq 'team'
        $count=if($team){15}else{8}
        if($pairs.Count -ne $count -or @($pairs.before.seed|Sort-Object -Unique).Count -ne $count){throw "Scenario count $name"}
        foreach($pair in $pairs){
            $x=$pair.before
            $y=$pair.after
            if($x.seed -ne $y.seed -or ($x.health -gt 0 -and $y.health -eq 0)){throw "New casualty $name"}
            foreach($v in $x,$y){
                $points=40*$v.hits+160*$v.kills+$v.health-$v.shots
                if($team){$points+=$v.health+$v.ally}
                if($points -ne $v.reward){throw "Score mismatch $name"}
            }
            if($team){
                $floor=if($x.seed -eq 2033852){[Math]::Max(16,[int]$x.health)}else{$x.health}
                if($y.health+12 -lt $floor -or $y.reward+120 -lt $x.reward -or ($floor -gt 0 -and $y.health -eq 0)){throw 'Team safety regression'}
            }elseif($y.health -lt $x.health -or $y.reward -lt $x.reward){throw 'Holdout regression'}
        }
        $before=($pairs.before|Measure-Object reward -Sum).Sum
        $after=($pairs.after|Measure-Object reward -Sum).Sum
        $hp0=($pairs.before|Measure-Object health -Sum).Sum
        $hp1=($pairs.after|Measure-Object health -Sum).Sum
        if($after -le $before -or $hp1 -lt $hp0){throw "Failed $name improvement"}
        if(!$team -and ($before -ne $a.ticket.score.held_before -or $after -ne $a.ticket.score.held_after)){throw 'Mismatched totals'}
        "PASS $name pairs=$count reward=$before->$after health=$hp0->$hp1"
    }
    $oldSearch=(Get-Content evidence/h15a/arena.json -Raw|ConvertFrom-Json).upgrade.development.calibration
    if($oldSearch.persona -ne 1 -or $d.calibration.persona -ne 2){throw 'Persona signal'}
    if(!$d.calibration.accepted){
        $objective=($d.calibration.train.after|ForEach-Object{$_.reward+3*($_.health-$_.shots)}|Measure-Object -Sum).Sum
        if($objective -ne $d.calibration.cold.objective){throw 'Cautious search objective'}
        "PASS arena persona=$($d.calibration.persona) objective=$objective"
    }
    'PASS cube, paper and arena receipts'
    if($Release){
        $rows=@(Get-Content dist/H16-SHA256.txt)
        if($rows.Count -ne 3){throw 'Expected three releases'}
        foreach($row in $rows){
            if($row -notmatch '^([0-9A-F]{64})  (Haiyue[A-Za-z-]+-0\.39\.0(?:-Windows-x64|-source)?\.zip)$'){throw 'Invalid archive'}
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
