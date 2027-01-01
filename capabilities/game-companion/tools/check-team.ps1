#requires -Version 7.4
param([string]$Exe='dist/HaiyuePet.exe')
$ErrorActionPreference='Stop'
$oldTemp=$env:TEMP
$oldTmp=$env:TMP
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $path=(Resolve-Path -LiteralPath $Exe).Path
    $env:TEMP=(New-Item -Path (Join-Path .tools ('team-web-'+[guid]::NewGuid())) -ItemType Directory).FullName
    $env:TMP=$env:TEMP
    New-Item -ItemType Directory -Path evidence -Force|Out-Null
    $prior=0
    foreach($i in 1..4){
        $mode=if($i -le 2){'--advance'}else{'--change'}
        $lines=& $path --buddy-test --tank --team-test $mode 2>&1 | Tee-Object -FilePath "evidence/team-session-$i.log" | Out-String
        $expected=if($i -le 2){'press'}else{'guard'}
        if($LASTEXITCODE -or $lines -notmatch "PASS team n=(\d+) .*choice=$expected next=$expected"){throw $lines}
        $count=[int]$Matches[1]
        if($i -gt 1){
            $opening=if($i -eq 4){'guard'}else{'press'}
            if(!$lines.Contains("restored $prior samples, opening $opening")){throw 'Previous opening not restored'}
        }
        if($count -lt $prior+16){throw 'Missing observations'}
        $prior=$count
        Write-Output "PASS $i $mode n=$count next=$expected"
    }
    & ./tools/check-arcade.ps1 -Exe $path -Evidence evidence/team-regression -Modes buddy -Games @('mcr','path','ink','pool','pool3','tank','pong','fps')
}finally{
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    Pop-Location
}

