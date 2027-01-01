#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Search.exe',[string]$Evidence='evidence\search')
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try{
  $path=(Resolve-Path $Exe).Path
  $logs=Join-Path $Evidence 'release'
  New-Item -Force -ItemType Directory $logs|Out-Null
  foreach($test in 'verify-plugins','verify-mines'){
    node "brain/$test.mjs" $path | Tee-Object (Join-Path $Evidence "$test.log")
    if($LASTEXITCODE){throw $test}
  }
  node brain/bench-globe.mjs 10000 73000031 $path --spread | Tee-Object (Join-Path $Evidence holdout.jsonl)
  if($LASTEXITCODE){throw 'Globe regression'}
  $games='pool','spider','path','mine','globe','gems','sudoku','blocks','merge','crate','tank','fps','mcr','ink','pool3','pong'
  $cases=@($games|ForEach-Object {"--lab-test --$_"})
  $cases+='--lab-test --globe --transfer','--lab-test --pool3 --transfer','--lab-test --gems --transfer','--lab-test --pong --model-fixture','--buddy-test --globe --solve','--buddy-test --globe --blast-test'
  foreach($case in $cases){
    $opts=$case.Split(' ')
    $log=Join-Path $logs ($case.Replace(' --','-').TrimStart('-')+'.log')
    $run=& $path @opts 2>&1|Tee-Object -FilePath $log|Out-String
    $game=$opts[1].TrimStart('-')+'-v1'
    if($LASTEXITCODE -or !$run.Contains("PASS $game")){throw "Check $log"}
    if($opts[0] -eq '--lab-test' -and !$case.Contains('--model-fixture')){
      if(!$run.Contains("WASM $game") -or !$run.Contains('moved, rollback')){throw "Plugin not exercised: $log"}
    }
    if($case.Contains('--transfer') -and !$run.Contains('迁移搜索程序')){throw "Missing transfer: $log"}
    $run -split '\r?\n'|Where-Object {$_ -match '^PASS'}
  }
  node brain/export-plugins.mjs $path $Evidence
  if($LASTEXITCODE){throw 'Plugin export verification failed'}
  Get-FileHash $path
} finally {Pop-Location}

