# Offline only. All native trials use disposable profiles, never user strategies.
param([string]$Executable='dist\HaiyuePet-Rust.exe',[switch]$AllTactics)
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $exe=(Resolve-Path -LiteralPath $Executable).Path
    node brain/verify-rust.mjs
    if($LASTEXITCODE){throw 'Planner ABI check failed'}
    $runs=@(
        @{Game='2048'; Sample=$true; Expected='installed, reopened, moved, rollback'},
        @{Game='2048'; Expected='第 3 轮胜出'},
        @{Game='blocks'; Expected='exhausted budget, original preserved'},
        @{Game='gems'; Expected='exhausted budget, original preserved'},
        @{Game='pong'; Expected='installed, reopened, moved, rollback'}
    )
    if($AllTactics){
        foreach($game in 'tank','ink','fps','台球','3D台球','麻将','阡陌','蜘蛛牌'){
            $runs+=@{Game=$game;Expected='PASS '}
        }
    }
    foreach($run in $runs){
        $flags=@('--rust-test',"--$($run.Game)")
        if($run.Sample){$flags+='--rust-sample'}
        $out=& $exe @flags 2>&1
        if($LASTEXITCODE -or !($out -match '^PASS ') -or !($out -match $run.Expected)){
            $out|Select-Object -Last 10
            throw "Trial failed $flags"
        }
        if(!$run.Sample -and !($out -match 'E0425')){throw "No compiler feedback $flags"}
        $out|Select-String '^PASS |胜出|三轮结束'
    }
} finally {Pop-Location}
