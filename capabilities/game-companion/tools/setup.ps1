#requires -Version 7.4
# Bootstrap from an audited checkout, or run from an installed signed play package.
[CmdletBinding()]
param([string]$Id='play',[string]$HostExe,[string]$Tag,[switch]$Rollback,[switch]$Cached)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/online.ps1"
$root=Join-Path $env:LOCALAPPDATA 'HaiyuePet/adapters'
$base=Join-Path $env:LOCALAPPDATA 'Servant-Plugins'
[void][IO.Directory]::CreateDirectory($base)
function Assert-Directory([string]$path) {
    $current=Get-Item -LiteralPath $path
    while ($current) {
        if ($current.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw '不能安装到链接目录'}
        $current=$current.Parent
    }
}
Assert-Directory $base
$active=Join-Path $env:LOCALAPPDATA 'HaiyuePet/extensions/play.json'
$previous=Join-Path $base 'previous.json'
if ($Rollback) {
    if ($Id -ne 'play') {throw '这里只支持回退陪玩扩展'}
    $old=Get-Content $previous -Raw|ConvertFrom-Json
    if ($old.id -cne 'play' -or (Get-FileHash -LiteralPath $old.executable).Hash -ne $old.sha256) {throw '旧版本不可用'}
    $saved=[IO.File]::ReadAllBytes($active)
    [IO.File]::Move($previous,$active,$true)
    [IO.File]::WriteAllBytes($previous,$saved)
    "已恢复 play $($old.version)"
    return
}
if (!$Cached) {& "$PSScriptRoot/adapters.ps1" Online -Tag $Tag}
$envlp=(Get-Content "$root/source.json" -Raw|ConvertFrom-Json -AsHashtable).envelope
$floor=Get-Content "$root/release.json" -Raw|ConvertFrom-Json
$c=Confirm-Release $envlp $floor.sequence
if ($envlp.payload -cne $floor.payload) {throw '签名目录不匹配'}
$p=$c.plugins|Where-Object id -CEQ $Id
if (!$p -or ($Id -ne 'play' -and $p.kind -ne 'avatar')) {throw '请选择陪玩扩展或形象包'}
if ($Id -ne 'play') {
    $hostFile=Get-Item -LiteralPath $HostExe
    if ($hostFile.Name -ine 'HaiyuePet.exe') {throw '请选择 HaiyuePet.exe'}
    $base=Join-Path $hostFile.DirectoryName 'avatars'
    [void][IO.Directory]::CreateDirectory($base)
    Assert-Directory $base
    $dest=Join-Path $base $Id
} else {
    $dest=Join-Path $base "play-$($p.version)"
}
if (Test-Path -LiteralPath $dest) {throw '目标目录已存在，请从已有安装切换或先备份移走'}
$stage=Join-Path $base ('incoming-'+[guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
try {
    $zip=Join-Path $stage 'package.zip'
    Save-SignedAsset $p $zip
    $z=[IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $total=0
        foreach ($e in $z.Entries) {
            $total+=$e.Length
            if (!$e.FullName.StartsWith("$Id/",[StringComparison]::Ordinal) -or $total -gt 256MB -or
                $e.FullName -cnotmatch '^[a-zA-Z0-9_.-]+(/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*)+$') {throw '非法包路径或大小'}
        }
        [IO.Compression.ZipFileExtensions]::ExtractToDirectory($z,"$stage/payload")
    } finally {$z.Dispose()}
    if ($Id -eq 'play') {
        [IO.Directory]::Move("$stage/payload",$dest)
        if (Test-Path $active) {Copy-Item -LiteralPath $active -Destination $previous -Force}
        & "$dest/play/tools/register.ps1" Install
        "已注册 play $($p.version)，请从宿主重新打开陪玩"
    } else {
        $avatar=Get-Content -LiteralPath "$stage/payload/$Id/avatar.json" -Raw|ConvertFrom-Json
        if ($avatar.id -cne $Id -or $avatar.version -ne $p.version) {throw '形象信息不一致'}
        [IO.Directory]::Move("$stage/payload/$Id",$dest)
        "已添加 $Id，请在宿主形象菜单预览并启用"
    }
} finally {
    $resolved=(Resolve-Path -LiteralPath $stage).Path
    if ([IO.Path]::GetDirectoryName($resolved) -eq $base -and [IO.Path]::GetFileName($resolved) -match '^incoming-[a-f0-9]{32}$') {
        Assert-Directory $stage
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
