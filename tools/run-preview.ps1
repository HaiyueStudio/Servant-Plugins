#requires -Version 7.4
param(
    [ValidateSet('Pet','Gallery','Window','Frames','Office','Projects','Text','Guide')]
    [string]$App='Pet',
    [switch]$VerifyOnly
)
$ErrorActionPreference='Stop'
$old=$env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA=Join-Path $PSScriptRoot 'profile'
    # Pins are part of this local launcher. They help detect broken copies,
    # not a replacement of the trusted launcher itself. Never hash user files.
    $pins=ConvertFrom-Json -AsHashtable -InputObject '__STATIC_HASHES__'
    $routes=@{
        Guide=@('guide.ps1','guide.json')
        Gallery=@('HaiyuePet.exe','appearance/gallery.ps1','appearance/install.ps1','appearance/repository/index.json')
        Window=@('tools/dist/ServantWindow.exe','tools/dist/servant-tools.exe')
        Frames=@('tools/dist/ServantWindow.exe','tools/dist/servant-tools.exe')
        Office=@('tools/dist/ServantOffice.exe','tools/dist/servant-tools.exe')
        Projects=@('tools/dist/ServantProjects.exe','tools/dist/servant-tools.exe')
        Text=@('tools/dist/ServantText.exe')
        Pet=@('HaiyuePet.exe')
    }
    $files=if($VerifyOnly){$pins.Keys}else{$routes[$App]}
    foreach($dir in $PSScriptRoot,$env:LOCALAPPDATA){
        if(![IO.Directory]::Exists($dir) -or ([IO.File]::GetAttributes($dir) -band [IO.FileAttributes]::ReparsePoint)){
            throw '预览目录或档案目录已变更，请恢复原始目录。'
        }
    }
    foreach($name in $files){
        $path=$PSScriptRoot
        foreach($part in $name.Split('/')){
            $path=Join-Path $path $part
            if(![IO.Path]::Exists($path) -or ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint)){
                throw "文件缺失或被替换为链接。$name"
            }
        }
        if([IO.FileInfo]::new($path).Length -gt 128MB -or
           (Get-FileHash -LiteralPath $path).Hash -cne $pins[$name]){
            throw "预览文件已改变，请用可信的安装包创建新预览。$name"
        }
    }
    if($VerifyOnly){
        "Verified $($pins.Count) static files in this preview"
        return
    }
    if($App -eq 'Guide'){
        & "$PSScriptRoot/guide.ps1"
        return
    }
    if($App -eq 'Gallery'){
        . "$PSScriptRoot/appearance/gallery.ps1"
        $start=@{ProfileDir=$env:LOCALAPPDATA;HostExe="$PSScriptRoot/HaiyuePet.exe";
            Index="$PSScriptRoot/appearance/repository/index.json";IndexSha256='__GALLERY_SHA256__'}
        Show-AppearanceGallery @start
        return
    }
    $exe=Join-Path $PSScriptRoot $routes[$App][0]
    if($App -eq 'Frames'){& $exe --frames}else{& $exe}
}catch{
    if($VerifyOnly){throw}
    Add-Type -AssemblyName System.Windows.Forms
    [void][System.Windows.Forms.MessageBox]::Show($_.Exception.Message,'Servant 预览','OK','Error')
}finally{$env:LOCALAPPDATA=$old}
