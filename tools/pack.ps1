#requires -Version 7.4
param([string]$OutputDir)
# Called in a workspace after validation. No package metadata in avatar payloads.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$root=(Resolve-Path "$PSScriptRoot/..").Path
$pkg=Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json
$id=$pkg.servant.id
if ($id -cnotmatch '^[a-z0-9_-]+(\.[a-z0-9_-]+)*$' -or $pkg.version -notmatch '^\d+\.\d+\.\d+$') {throw 'Invalid package identity'}
$play="$root/capabilities/game-companion"
if ($env:SERVANT_PREBUILT -ne '1' -and $id -eq 'play') {
    & "$play/tools/build.ps1"
}
$files=[ordered]@{}
$thirdParty=$pkg.servant.kind -ceq 'capability' -and $pkg.servant.runtime -ceq 'native' -and $id -notin 'tools','play'
if ($pkg.servant.kind -ceq 'capability') {
    & node "$root/tools/validate.mjs" .
    if ($LASTEXITCODE) {throw "Invalid desktop capability"}
}
function Add-PluginFile([string]$Relative,[string]$Entry) {
    if ($Entry -match '[\\:]|(^|/)\.\.?(/|$)' -or $Entry.StartsWith('/')) {throw "Invalid entry $Entry"}
    $file=Get-Item -LiteralPath $Relative
    if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw "Invalid file $Relative"}
    $files.Add("$id/$Entry",$file.FullName)
}
if ($pkg.servant.kind -eq 'avatar') {
    foreach ($f in (Get-ChildItem -LiteralPath content -Force | Sort-Object Name)) {
        if ($f.Name -cnotmatch '^(avatar\.json|[a-z0-9_.-]+\.(hya|png))$') {throw "Unexpected resource $f"}
        Add-PluginFile $f.FullName $f.Name
    }
} elseif ($id -eq 'tools') {
    foreach ($f in 'dist/servant-tools.exe','dist/ServantOffice.exe','dist/ServantWindow.exe','dist/ServantProjects.exe','dist/ServantText.exe','tools/register.ps1','package.json'){
        Add-PluginFile $f $f
    }
} elseif ($id -eq 'play') {
    foreach ($f in 'tools/register.ps1','tools/adapters.ps1','tools/online.ps1','tools/center.ps1','tools/setup.ps1','tools/check-extension.ps1','Cargo.toml','dist/servant-play.exe',
        'dist/capabilities/haiyue.partner/plugin.json','dist/capabilities/haiyue.partner/game-partner.exe') {
        Add-PluginFile $f $f
    }
    Add-PluginFile 'target/pins/kit-pins.txt' 'tools/kit-pins.txt'
    $pin=(Get-Content -LiteralPath target/pins/service-pins.txt -Raw).Trim()
    if ($pin -ne (Get-FileHash dist/capabilities/haiyue.partner/game-partner.exe).Hash) {throw 'Arcade digest mismatch'}
} elseif ($thirdParty) {
    $paths = if ($null -eq $pkg.servant.files) { @($pkg.servant.entry) } else { $pkg.servant.files }
    foreach ($rel in $paths | Sort-Object -CaseSensitive) {
        $cursor=$PWD.Path
        foreach($part in $rel.Split('/')) {
            $cursor=Join-Path $cursor $part
            if ((Get-Item -LiteralPath $cursor -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Linked path $rel"}
        }
        Add-PluginFile $cursor $rel
    }
} elseif ($pkg.servant.kind -eq 'game') {
    if ($pkg.servant.runtime -eq 'arcade') {
        $content=(Resolve-Path content).Path
        foreach ($f in Get-ChildItem -LiteralPath $content -File -Force -Recurse | Sort-Object FullName) {
            Add-PluginFile $f.FullName ([IO.Path]::GetRelativePath($content,$f.FullName).Replace('\','/'))
        }
    } elseif ($pkg.servant.runtime -eq 'driver') {
        if ((Get-Content Cargo.toml -Raw) -match '(?m)^reproducible-msvc\s*=\s*true\s*$') {
            & cargo rustc --release --locked --target-dir target --bin driver -- -C link-arg=/Brepro
        } else {
            & cargo build --release --locked --target-dir target --bin driver
        }
        if ($LASTEXITCODE) {throw 'Driver build failed'}
        $desc=(& ./target/release/driver.exe --describe|Out-String).Trim()
        if ($LASTEXITCODE) {throw 'Driver did not supply a manifest'}
        [IO.File]::WriteAllText("$PWD/target/plugin.json",$desc)
        Add-PluginFile target/release/driver.exe 'provider/driver.exe'
        Add-PluginFile target/plugin.json 'provider/plugin.json'
    } elseif ($pkg.servant.runtime -in 'kit','provider') {
        . "$PSScriptRoot/native.ps1"
        Add-NativeGame $pkg $play
    }
} else {throw "Unknown packager for $id"}
if (!$OutputDir) {$OutputDir="$root/dist"}
$out=(New-Item -ItemType Directory -Path $OutputDir -Force).FullName
$target=Join-Path $out "$id-$($pkg.version).zip"
$tmp=Join-Path $out ([guid]::NewGuid().ToString('N')+'.tmp')
try {
    $inventory=[ordered]@{}
    foreach ($key in $files.Keys) {$inventory[$key.Substring($id.Length+1)]=$files[$key]}
    [IO.File]::WriteAllText("$tmp.json",($inventory|ConvertTo-Json -Compress))
    & node "$root/tools/manifest.mjs" "$tmp.json" "$tmp.manifest"
    if ($LASTEXITCODE) {throw 'Manifest generation failed'}
    $inventoryHashes=@{}
    foreach($file in (Get-Content -LiteralPath "$tmp.manifest" -Raw | ConvertFrom-Json).files) {
        $inventoryHashes["$id/$($file.path)"]=$file.sha256
    }
    if ($thirdParty -or $pkg.servant.kind -eq 'game') {Add-PluginFile "$tmp.manifest" 'manifest.json'}
    $archive=[IO.Compression.ZipFile]::Open($tmp,'Create')
    try {
        foreach ($entry in $files.Keys) {
            $member=$archive.CreateEntry($entry,[IO.Compression.CompressionLevel]::Fastest)
            $member.LastWriteTime=[datetimeoffset]'2000-01-01T00:00:00Z'
            $stream=$member.Open()
            try {
                $source=[IO.File]::OpenRead($files[$entry])
                try { $source.CopyTo($stream) } finally { $source.Dispose() }
            } finally { $stream.Dispose() }
        }
    } finally { $archive.Dispose() }
    $archive=[IO.Compression.ZipFile]::OpenRead($tmp)
    try {
        if ($files.Count -ne $archive.Entries.Count) {throw 'Incorrect ZIP entry count'}
        foreach ($entry in $files.Keys) {
            $stream=$archive.GetEntry($entry).Open()
            try { $hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
            finally { $stream.Dispose() }
            if ($inventoryHashes.ContainsKey($entry) -and $inventoryHashes[$entry] -ne $hash) {throw "Inventory digest mismatch $entry"}
            if ($hash -ne (Get-FileHash -LiteralPath $files[$entry]).Hash) {throw "ZIP validation failed $entry"}
        }
    } finally { $archive.Dispose() }
    [IO.File]::Move($tmp,$target,$true)
    [IO.File]::Move("$tmp.manifest","$target.manifest.json",$true)
    "Packed $target ($($files.Count) verified files)"
} finally {
    foreach ($path in $tmp,"$tmp.json","$tmp.manifest") {if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }}
}
