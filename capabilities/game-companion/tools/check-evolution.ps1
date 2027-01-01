#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Evolution.exe',[string]$Evidence='evidence\adaptive')
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $ids=@('sudoku','gems','blocks')
    & ./tools/check-arcade.ps1 -Exe $Exe -Games $ids -Modes lab,buddy -Evidence $Evidence
    foreach($game in $ids){
        foreach($mode in 'solve','model-fixture','series'){
            $kind=if($mode -eq 'solve'){'buddy-test'}else{'lab-test'}
            $log=Join-Path $Evidence "$mode-$game.log"
            $text=& $Exe "--$kind" "--$game" "--$mode" 2>&1 |Tee-Object -FilePath $log|Out-String
            if($LASTEXITCODE -or !$text.Contains("PASS $game-v1")){throw "Failed $mode for $game. See $log"}
            $text -split '\r?\n' |Where-Object {$_ -match '^PASS '}
        }
    }
}finally{Pop-Location}
