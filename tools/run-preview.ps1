#requires -Version 7.4
param([ValidateSet('Pet','Gallery','Window','Frames','Office','Projects','Text','Guide')][string]$App='Pet')
$ErrorActionPreference='Stop'
$old=$env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA=Join-Path $PSScriptRoot 'profile'
    if($App -eq 'Guide'){
        & "$PSScriptRoot/guide.ps1"
        return
    }
    if($App -eq 'Gallery'){
        try{
            . "$PSScriptRoot/appearance/gallery.ps1"
            $start=@{ProfileDir=$env:LOCALAPPDATA;HostExe="$PSScriptRoot/HaiyuePet.exe";
                Index="$PSScriptRoot/appearance/repository/index.json";IndexSha256='__GALLERY_SHA256__'}
            Show-AppearanceGallery @start
        }catch{
            Add-Type -AssemblyName System.Windows.Forms
            [void][System.Windows.Forms.MessageBox]::Show($_.Exception.Message,'形象与动作','OK','Error')
        }
        return
    }
    if($App -eq 'Frames'){
        & "$PSScriptRoot/tools/dist/ServantWindow.exe" --frames
        return
    }
    $exe=if($App -eq 'Pet'){"$PSScriptRoot/HaiyuePet.exe"}else{"$PSScriptRoot/tools/dist/Servant$App.exe"}
    & $exe
}finally{$env:LOCALAPPDATA=$old}
