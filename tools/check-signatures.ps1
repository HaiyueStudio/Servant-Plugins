#requires -Version 7.4
param([string]$Envelope="$PSScriptRoot/../dist/p03/signed.json")
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../capabilities/game-companion/tools/online.ps1"
$valid=if (Test-Path -LiteralPath $Envelope) {Get-Content -Raw -LiteralPath $Envelope|ConvertFrom-Json -AsHashtable} else {Get-SignedRelease}
$record=Confirm-Release $valid
"PASS verified $($record.tag)"
foreach ($field in 'payload','signature') {
    $tamper=@{}+$valid
    $b=[Convert]::FromBase64String($valid[$field])
    $b[5]=$b[5] -bxor 1
    $tamper[$field]=[Convert]::ToBase64String($b)
    try {$null=Confirm-Release $tamper;throw 'Accepted modified data'}
    catch {if ($_.Exception.Message -notmatch '发行签名无效') {throw}}
    "PASS modified $field rejected"
}
try {$null=Confirm-Release $valid ($record.sequence+1);throw 'Accepted stale catalog'}
catch {if ($_.Exception.Message -notmatch '拒绝旧版') {throw}}
'PASS stale catalog rejected'
