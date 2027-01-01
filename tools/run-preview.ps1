#requires -Version 7.4
param([ValidateSet('Pet','Window','Office','Projects','Text')][string]$App='Pet')
$ErrorActionPreference='Stop'
$old=$env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA=Join-Path $PSScriptRoot 'profile'
    $exe=if($App -eq 'Pet'){"$PSScriptRoot/HaiyuePet.exe"}else{"$PSScriptRoot/tools/dist/Servant$App.exe"}
    & $exe
}finally{$env:LOCALAPPDATA=$old}
