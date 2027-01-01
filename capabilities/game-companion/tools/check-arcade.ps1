#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Search.exe',[string]$Evidence='.tools',
    [ValidateSet('lab','buddy','web')][string[]]$Modes=@('lab','buddy','web'),
    [ValidateSet('mine','globe','sudoku','gems','blocks','merge','crate','spider','path','fps','pool','pool3','mcr','ink','pong','tank')][string[]]$Games=@('mine','globe','sudoku','gems','blocks','merge','crate','spider','path','fps','pool','pool3','mcr','ink','pong','tank'))
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $exePath=(Resolve-Path -LiteralPath $Exe).Path
    New-Item -ItemType Directory -Path $Evidence -Force|Out-Null
    foreach($mode in $Modes){
        foreach($game in $Games){
            if($mode -eq 'web' -and $game -ne 'pong'){continue}
            $opts=@("--$mode-test")
            if($mode -ne 'web'){$opts+="--$game"}
            if($game -in 'ink','pong' -and $mode -eq 'buddy'){$opts+='--maple'}
            $expected=if($mode -eq 'web'){'PASS WebView2'}else{"PASS $game-v1"}
            $log=Join-Path $Evidence "arc-$mode-$game.log"
            $run=& $exePath @opts 2>&1|Tee-Object -FilePath $log|Out-String
            if($LASTEXITCODE -or !$run.Contains($expected)){throw $run}
            if($mode -eq 'lab' -and !$run.Contains('moved, rollback')){throw $run}
            if($mode -eq 'buddy' -and !$run.Contains('controller ready role=')){throw $run}
            $run -split '\r?\n' | Where-Object {$_ -match '^(QA Trial|PASS|controller ready)'}
        }
    }
    Get-FileHash -LiteralPath $exePath
}finally{Pop-Location}
