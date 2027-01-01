#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Path.exe',[string]$Evidence='evidence\path',
    [ValidateSet('path','pong','pool','pool3')][string[]]$Games=@('path','pong','pool','pool3'))
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $exePath=(Resolve-Path -LiteralPath $Exe).Path
    New-Item -ItemType Directory -Path $Evidence -Force|Out-Null
    Push-Location "$PSScriptRoot/../../../authoring"
    try { node --conditions=import tools/daily.mjs ../../Engine --check } finally { Pop-Location }
    if($LASTEXITCODE){throw 'HYA mismatch'}
    foreach($game in $Games){
        $variants=if($game -eq 'path'){@('shared','race')}else{@('duel')}
        foreach($variant in $variants){
        foreach($role in 'whale','maple'){
            $opts=@('--duel-test',"--$game")
            if($role -eq 'maple'){$opts+='--maple'}
            $label=$game
            if($variant -eq 'race'){$opts+='--race';$label+='-race'}
            $log=Join-Path $Evidence "$label-$role.log"
            $run=& $exePath @opts 2>&1|Tee-Object -FilePath $log|Out-String
            if($LASTEXITCODE -or !$run.Contains("PASS duel role=$role jump praise bubbles restart")){throw $run}
            foreach($kind in 'Win','Praise'){
                if([regex]::Matches($run,"duel $kind role=$role ").Count -ne 1){throw $run}
            }
            foreach($phase in 'victory','gameover'){
                if(!$run.Contains("game: `"$game-v1`"") -or !$run.Contains("phase: `"$phase`"")){throw $run}
            }
            "$label / $role OK"
        }
        }
    }
    Get-FileHash -LiteralPath $exePath
}finally{Pop-Location}
