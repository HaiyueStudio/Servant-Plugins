#requires -Version 7.4
# Stage fresh release sources without changing any installed actor or SQLite data.
param([string]$Destination='dist/avatars',[string]$Archives='dist/avatar-packs')
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    foreach($folder in $Destination,$Archives){
        if(!(Test-Path -LiteralPath $folder)){New-Item -ItemType Directory -Path $folder | Out-Null}
    }
    foreach($id in 'haiyue.whale','haiyue.maple','haiyue.swordsman'){
        $src=Join-Path 'avatars' $id
        $manifest=Get-Content -LiteralPath (Join-Path $src 'avatar.json') -Raw | ConvertFrom-Json
        if($manifest.id -cne $id -or $manifest.version -notmatch '^\d+\.\d+\.\d+$'){throw "Unexpected package $id"}
        $files=@('avatar.json') + @($manifest.pages.PSObject.Properties.Value.image) + @($manifest.clips.PSObject.Properties.Value.file)
        $files=@($files|Sort-Object -Unique)
        if($files.Count -ne @(Get-ChildItem -LiteralPath $src -Force).Count){throw "Unexpected files in $src"}
        $dest=Join-Path $Destination $id
        if(!(Test-Path -LiteralPath $dest)){New-Item -ItemType Directory -Path $dest|Out-Null}
        foreach($f in $files){
            if($f -cnotmatch '^(avatar\.json|[a-z0-9_-]+\.(hya|png))$'){throw "Invalid path $f"}
            $from=Join-Path $src $f
            $to=Join-Path $dest $f
            if(!(Test-Path -LiteralPath $to)){Copy-Item -LiteralPath $from -Destination $to}
            if((Get-FileHash -LiteralPath $to).Hash -ne (Get-FileHash -LiteralPath $from).Hash){throw "Modified source already exists at $to. Use a fresh destination."}
        }
        $archive=Join-Path $Archives "$id-$($manifest.version).zip"
        if(!(Test-Path -LiteralPath $archive)){
            [IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path $src).Path,$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($archive),[IO.Compression.CompressionLevel]::Optimal,$true)
        }
        $zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path $archive).Path)
        try{
            if($zip.Entries.Count -ne $files.Count){throw "Unexpected entries in $archive"}
            foreach($f in $files){
                $stream=$zip.GetEntry("$id/$f").Open()
                try{$hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))}finally{$stream.Dispose()}
                if($hash -ne (Get-FileHash -LiteralPath (Join-Path $src $f)).Hash){throw "Stale archive $archive"}
            }
        }finally{$zip.Dispose()}
        "$id $($files.Count) files SHA256 $((Get-FileHash -LiteralPath $archive).Hash)"
    }
}finally{Pop-Location}
