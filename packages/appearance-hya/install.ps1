#requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Status','Install','Rollback','Remove','Enable','Disable')][string]$Action,
    [Parameter(Mandatory)][string]$ProfileDir,
    [string]$HostExe="$PSScriptRoot/../../../Servant/target/release/haiyue-pet.exe",
    [ValidateSet('Provider','Asset')][string]$Kind='Asset',
    [ValidatePattern('^[a-z0-9-]+(\.[a-z0-9-]+)*$')][string]$Id,
    [string]$Index="$PSScriptRoot/../../dist/appearance/repository/index.json",
    [string]$IndexSha256
)
$ErrorActionPreference='Stop'
$old=$env:LOCALAPPDATA
$exe=(Resolve-Path -LiteralPath $HostExe).Path
function Invoke-AppearanceHost([string[]]$Command){
    $answer=& $exe --appearance @Command 2>&1|Out-String
    if($LASTEXITCODE){throw "Native appearance operation failed. $answer"}
    $answer | ConvertFrom-Json
}
function Read-VerifiedBytes([string]$File,[string]$Sha,[int]$Limit){
    $info=Get-Item -Force -LiteralPath $File
    if($Sha -cnotmatch '^[a-fA-F0-9]{64}$' -or $info.PSIsContainer -or ($info.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $info.Length -gt $Limit -or $info.Length -lt 1){throw 'Expected a bounded regular artifact with a trusted SHA-256'}
    $data=[IO.File]::ReadAllBytes($info.FullName)
    if($data.Length -gt $Limit -or [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($data)) -ne $Sha){
        throw "Integrity mismatch for $($info.Name)"
    }
    return ,$data
}
function Expand-VerifiedArt([byte[]]$Blob,[string]$Asset,[string]$Folder){
    $archive=[IO.Compression.ZipArchive]::new([IO.MemoryStream]::new($Blob))
    try{
        if($archive.Entries.Count -gt 64){throw 'Too many avatar files'}
        $budget=64MB
        $names=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach($entry in $archive.Entries){
            $name=$entry.Name
            $budget-=$entry.Length
            if($entry.FullName -cne "$Asset/$name" -or $name -cnotmatch '^(avatar\.json|[a-z0-9_-][a-z0-9_.-]{0,58}\.(png|hya))$' -or
                $name -match '^(con|prn|nul|aux|com\d|lpt\d)\.' -or $budget -lt 0 -or $entry.Length -lt 1 -or
                $entry.Length -gt 8MB -or !$names.Add($name)){throw 'Invalid avatar file or byte limit'}
            $source=$entry.Open()
            try{
                $buf=[byte[]]::new($entry.Length)
                $source.ReadExactly($buf,0,$buf.Length)
                if($source.ReadByte() -ne -1){throw 'Archive entry exceeded declared length'}
                [IO.File]::WriteAllBytes((Join-Path $Folder $name),$buf)
            }finally{$source.Dispose()}
        }
    }finally{$archive.Dispose()}
}
$stage=$null
try{
    $profilePath=[IO.Path]::GetFullPath($ProfileDir)
    if(!(Test-Path -LiteralPath $profilePath -PathType Container)){throw 'Select an existing profile directory'}
    if((Get-Item -LiteralPath $profilePath -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Profile links are not allowed'}
    $env:LOCALAPPDATA=$profilePath
    if($Action -eq 'Status'){return Invoke-AppearanceHost @('status')}
    if(!$Id -or $Id.Length -gt 64){throw 'The target ID is required'}
    $operation=($Action+'-'+$Kind).ToLowerInvariant()
    if($Action -ne 'Install'){return Invoke-AppearanceHost @($operation,$Id)}
    $path=(Resolve-Path -LiteralPath $Index).Path
    $utf8=[Text.UTF8Encoding]::new($false,$true)
    $catalog=$utf8.GetString((Read-VerifiedBytes $path $IndexSha256 128KB))|ConvertFrom-Json -Depth 10
    if($catalog.format -ne 1){throw 'Incompatible appearance index'}
    $parent=$Kind -eq 'Provider'
    $record=if($parent){$catalog.provider}else{$catalog.assets|Where-Object id -CEQ $Id}
    $suffix=if($parent){'json'}else{'zip'}
    if(@($record).Count -ne 1 -or $record.id -cne $Id -or $record.version -notmatch '^\d+\.\d+\.\d+$' -or
       $record.file -cne "$Id-$($record.version).$suffix"){throw 'No matching artifact in index'}
    $limit=if($parent){8192}else{68MB}
    $blob=Read-VerifiedBytes (Join-Path (Split-Path -Parent $path) $record.file) $record.sha256 $limit
    $stage=[IO.Directory]::CreateTempSubdirectory('servant-hya-stage-')
    $descriptor=Join-Path $stage.FullName 'module.json'
    if($parent){
        $meta=$utf8.GetString($blob)|ConvertFrom-Json
        if($meta.id -cne $Id -or $meta.version -cne $record.version){throw 'Wrong parent identity'}
        [IO.File]::WriteAllBytes($descriptor,$blob)
        return Invoke-AppearanceHost @($operation,$descriptor)
    }
    $binding=$record.binding
    if($binding.asset -cne $Id -or $binding.version -cne $record.version -or $binding.provider -cne $catalog.provider.id){
        throw 'Wrong child identity'
    }
    $dir=[IO.Directory]::CreateDirectory((Join-Path $stage.FullName $Id)).FullName
    Expand-VerifiedArt $blob $Id $dir
    [IO.File]::WriteAllText($descriptor,($binding|ConvertTo-Json -Compress -Depth 6))
    return Invoke-AppearanceHost @($operation,$dir,$descriptor)
}finally{
    $env:LOCALAPPDATA=$old
    if($stage){
        $real=(Resolve-Path -LiteralPath $stage.FullName).Path
        if([IO.Path]::GetDirectoryName($real) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
           [IO.Path]::GetFileName($real).StartsWith('servant-hya-stage-') -and
           !((Get-Item -LiteralPath $real -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){
            Remove-Item -LiteralPath $real -Recurse -Force
        }
    }
}
