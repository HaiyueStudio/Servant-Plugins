#requires -Version 7.4
param([string]$Exe='dist/HaiyuePet.exe', [switch]$SkipRegression)
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$oldTemp=$env:TEMP
$oldTmp=$env:TMP
try {
    $app=(Resolve-Path -LiteralPath $Exe).Path
    $dir=New-Item -Path (Join-Path .tools ('tactics-'+[guid]::NewGuid())) -ItemType Directory
    $env:TEMP=$dir.FullName
    $env:TMP=$dir.FullName
    New-Item -Path evidence -ItemType Directory -Force|Out-Null
    function Invoke-PetTacticsFixture([string]$label,[string[]]$options,[string]$pass) {
        $lines=& $app --buddy-test @options 2>&1 | Tee-Object -FilePath "evidence/tactics-$label.log"
        if ($LASTEXITCODE -ne 0 -or !($lines -match $pass)) {
            $lines|Select-Object -Last 6
            throw "Failed fixture $label"
        }
        $lines|Select-String '^(PASS|restored|bubble|paired)'|ForEach-Object {$_.Line}
    }
    foreach($k in 1..4){
        $opt=if($k -gt 2){'--change'}else{'--advance'}
        Invoke-PetTacticsFixture "session-$k" @('--tank','--team-test',$opt) '^PASS team'
    }
    Invoke-PetTacticsFixture 'drill' @('--tank','--tactics-test','--short-drill') '^PASS stage'
    Invoke-PetTacticsFixture 'stage' @('--tank','--tactics-test') '^PASS stage'
    if(!$SkipRegression){
        & ./tools/check-arcade.ps1 -Exe $app -Evidence 'evidence/tactics-regression' -Modes buddy -Games @('merge','blocks','crate','mcr','path','ink','pool','pool3','tank','pong','fps')
        foreach($g in 'tank','pong','fps'){
            Invoke-PetTacticsFixture "qa-$g" @("--$g",'--adapt-test') '^PASS'
        }
    }
    Get-FileHash -LiteralPath $app|Format-List Hash,Path
}finally{
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    Pop-Location
}
