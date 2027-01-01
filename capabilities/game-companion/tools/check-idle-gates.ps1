#requires -Version 7.4
# Rejection-only synthetic inputs, kept separate from all release measurements.
$ErrorActionPreference='Stop'
. "$PSScriptRoot\idle-lab.ps1"
$project=(Resolve-Path "$PSScriptRoot\..").Path
$fixture=Join-Path $project ("target\reject-fixture-"+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixture|Out-Null
function Confirm-PetRejection([string]$Reason,[scriptblock]$Check){
    try{ $null=& $Check }catch{
        if(!$_.Exception.Message.Contains($Reason)){throw}
        "PASS blocked $Reason"
        return
    }
    throw "Gate failed: $Reason"
}
$rows=foreach($i in 0..9){
    $side=if($i%2){'candidate'}else{'base'}
    $file=Join-Path $fixture "$side.exe"
    if(!(Test-Path -LiteralPath $file)){Set-Content -LiteralPath $file -Value 'nonexecutable fixture for rejection tests' -NoNewline;Add-Content $file $side}
    [pscustomobject][ordered]@{
        start=([datetimeoffset]::UnixEpoch.AddMinutes($i)).ToString('o');pair=1+[int][math]::Floor($i/2);side=$side;ms=60000
        presents=1800-10*($i%2);errorPx=0;lateMs=0;samples=1800;transitions=100;warmMiB=80;peakMiB=81;cpuMachinePct=0.1
        adapter='fictional Dx12';sha256=(Get-FileHash $file).Hash
    }
}
function Confirm-InvalidSeries([string]$Reason){
    $rows |Export-Csv "$fixture\idle.csv"
    Confirm-PetRejection $Reason {Test-PetPairs $fixture}
}
$rows[0..8]|Export-Csv "$fixture\idle.csv"
Confirm-PetRejection 'five complete pairs' {Test-PetPairs $fixture}
Confirm-InvalidSeries 'Insufficient or inconsistent gain'
foreach($i in 1,3,5,7){$rows[$i].presents=1000}
$rows[9].presents=1800
Confirm-InvalidSeries 'Insufficient or inconsistent gain'
$rows[9].presents=1000
foreach($key in 'ms','side','errorPx','peakMiB','sha256','transitions','adapter','cpuMachinePct','lateMs'){
    $saved=$rows[3].$key
    $rows[3].$key=999999
    Confirm-InvalidSeries 'Rejected measurement 3'
    $rows[3].$key=$saved
}
Copy-PetSources $project "$fixture\base"
Get-PetSources "$fixture\base"|ConvertTo-Json|Set-Content "$fixture\base.json"
Copy-PetSources "$fixture\base" "$fixture\candidate"
Add-Content "$fixture\candidate\src\update.rs" '// unauthorized diff fixture'
Confirm-PetRejection 'Unexpected change to src/update.rs' {Assert-PetSnapshot $fixture candidate}
Confirm-PetRejection 'Limit' {Start-PetCandidate $fixture '1.0'}
'PASS negative gates: incomplete / weak / unstable / time / order / motion / memory / artifact / sequence / adapter / CPU / timing / scope / proposal'
