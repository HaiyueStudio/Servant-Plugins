#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Mines.exe',[string]$Evidence='evidence\mines')
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $path=(Resolve-Path $Exe).Path
    New-Item -Force -Type Directory $Evidence|Out-Null
    node brain/verify-mines.mjs $path | Tee-Object (Join-Path $Evidence standalone.log)
    if($LASTEXITCODE){throw 'WASM or migration regression'}
    $cases=@(
        '--buddy-test --globe --blast-test'
        '--buddy-test --globe --blast-test --maple'
        '--lab-test --globe --transfer'
    )
    foreach($game in 'mine','globe','gems'){
        $cases+="--buddy-test --$game"
        $cases+="--buddy-test --$game --solve"
        $cases+="--buddy-test --$game --resume-test"
        if($game -eq 'gems'){continue}
        $cases+="--lab-test --$game"
        $cases+="--lab-test --$game --series"
        $cases+="--lab-test --$game --model-fixture"
    }
    foreach($case in $cases){
        $opts=$case.Split(' ')
        $log=Join-Path $Evidence ($case.Replace(' --','-').TrimStart('-')+'.log')
        $run=& $path @opts 2>&1|Tee-Object -FilePath $log|Out-String
        $expected='PASS '+$opts[1].TrimStart('-')+'-v1'
        if($LASTEXITCODE -or !$run.Contains($expected)){throw "Failed $case, see $log"}
        if($case.Contains('--blast-test') -and !$run.Contains('gesture Blast')){throw $log}
        if($case.Contains('--resume-test') -and !$run.Contains('restored score=')){throw $log}
        if($case.Contains('--transfer') -and !$run.Contains('transfer: Some')){throw $log}
        $run -split '\r?\n'|Where-Object {$_ -match '^PASS'}
    }
    Get-FileHash $path
} finally { Pop-Location }

