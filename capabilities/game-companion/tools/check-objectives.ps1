#requires -Version 7.4
param([string]$Exe='dist/HaiyuePet.exe',[string[]]$Games=@('ink','fps','tank'))
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$oldTemp=$env:TEMP
$oldTmp=$env:TMP
try {
    $app=(Resolve-Path -LiteralPath $Exe).Path
    $env:TEMP=(New-Item -Path (Join-Path .tools ('squad-'+[guid]::NewGuid())) -ItemType Directory).FullName
    $env:TMP=$env:TEMP
    $fail=@()
    foreach($g in $Games){
        foreach($mode in 'learn','restore'){
            $options=@('--buddy-test',"--$g",'--squad-test')
            if($mode -eq 'restore'){$options+='--restore'}
            $result=& $app @options 2>&1 | Tee-Object -FilePath "evidence/objectives-$g-$mode.log"
            $result|Select-String '^(PASS|Pet:|ack |bubble )'|ForEach-Object{$_.Line.Substring(0,[Math]::Min($_.Line.Length,165))}
            if($LASTEXITCODE -or !($result -match "^PASS $mode")){
                $fail+=$g
                break
            }
        }
    }
    Get-FileHash $app|Format-List Hash,Path
    if($fail.Count){throw "Failed $fail"}
}finally{
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    Pop-Location
}
