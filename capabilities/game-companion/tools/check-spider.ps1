#requires -Version 7.4
param([string]$Exe='dist\HaiyuePet-Spider.exe',[string]$Evidence='evidence\spider',
      [ValidateSet('whale','maple')][string[]]$Roles=@('whale','maple'))
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $exePath=(Resolve-Path -LiteralPath $Exe).Path
    New-Item -ItemType Directory -Path $Evidence -Force|Out-Null
    Push-Location "$PSScriptRoot/../../../authoring"
    try { node --conditions=import tools/daily.mjs ../../Engine --check } finally { Pop-Location }
    if($LASTEXITCODE){throw 'HYA mismatch'}
    foreach($role in $Roles){
        $opts=@('--buddy-test','--spider','--spider-round')
        if($role -eq 'maple'){$opts+='--maple'}
        $log=Join-Path $Evidence "$role.log"
        $run=& $exePath @opts 2>&1|Tee-Object -FilePath $log|Out-String
        if($LASTEXITCODE -or !$run.Contains('PASS spider-round 107 moves 8 runs victory 4 stalls') -or !$run.Contains("controller ready role=$role")){throw "Failed $role. See $log"}
        $positions=[regex]::Matches($run,'gesture Carry at (-?\d+,-?\d+)')|ForEach-Object {$_.Groups[1].Value}|Sort-Object -Unique
        if($positions.Count -lt 100){throw "Too few distinct carry positions for $role"}
        "PASS $role $($positions.Count) distinct carrying positions"
    }
}finally{Pop-Location}
