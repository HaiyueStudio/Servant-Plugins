#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Planner.exe',[string]$Evidence='evidence\planner')
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    & ./tools/check-arcade.ps1 -Exe $Exe -Games merge,crate -Modes lab,buddy -Evidence $Evidence
    foreach($game in 'merge','crate'){
        foreach($mode in 'solve','model-fixture'){
            $kind=if($mode -eq 'solve'){'buddy-test'}else{'lab-test'}
            $log=Join-Path $Evidence "$mode-$game.log"
            $text=& $Exe "--$kind" "--$game" "--$mode" 2>&1 |Tee-Object -FilePath $log|Out-String
            if($LASTEXITCODE -or !$text.Contains("PASS $game-v1")){throw "Failed $mode for $game. See $log"}
            $text -split '\r?\n' |Where-Object {$_ -match '^PASS '}
        }
    }
}finally{Pop-Location}
