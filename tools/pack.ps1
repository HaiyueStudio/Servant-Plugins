#requires -Version 7.4
# Called in a workspace after validation. No package metadata in avatar payloads.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$root=(Resolve-Path "$PSScriptRoot/..").Path
$pkg=Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json
$id=$pkg.servant.id
if ($id -cnotmatch '^[a-z0-9_-]+(\.[a-z0-9_-]+)*$' -or $pkg.version -notmatch '^\d+\.\d+\.\d+$') {throw 'Invalid package identity'}
$files=[ordered]@{}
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
} elseif ($id -eq 'play') {
    foreach ($f in 'tools/register.ps1','tools/check-extension.ps1','Cargo.toml','dist/servant-play.exe',
        'dist/capabilities/haiyue.partner/plugin.json','dist/capabilities/haiyue.partner/game-partner.exe') {
        Add-PluginFile $f $f
    }
    $pin=(Get-Content -LiteralPath target/pins/service-pins.txt -Raw).Trim()
    if ($pin -ne (Get-FileHash dist/capabilities/haiyue.partner/game-partner.exe).Hash) {throw 'Arcade digest mismatch'}
    foreach ($line in Get-Content -LiteralPath target/pins/kit-pins.txt) {
        $kit,$code,$manifest=$line.Split(' ')
        if ($kit -cnotmatch '^local\.[a-z0-9-]+$') {throw "Invalid kit $kit"}
        $dir="dist/game-kits/$kit"
        if ((Get-FileHash "$dir/game-runtime.exe").Hash -ne $code -or (Get-FileHash "$dir/kit.json").Hash -ne $manifest) {throw "Unverified kit $kit"}
        $names=@('game-runtime.exe','kit.json')
        if ($kit -ne 'local.calendar') { $names+='LICENSE.txt','ThirdPartyNoticeText.txt' }
        if ($kit -eq 'local.ink') { $names+='THIRD_PARTY_NOTICES.txt' }
        if ($kit -eq 'local.maze') { $names+='HYA-FONT-LICENSE.txt' }
        foreach ($name in $names) {Add-PluginFile "$dir/$name" "$dir/$name"}
    }
    foreach ($provider in 'classic','plus') {
        $exe="relay-$provider.exe"
        $m=(& "./target/release/$exe" --describe | Out-String) | ConvertFrom-Json
        if ($LASTEXITCODE -or $m.entry -ne $exe -or $m.id -ne 'orbital.relay' -or $m.version -notmatch '^\d+\.\d+\.\d+$') {throw 'Invalid provider'}
        $dir="dist/game-providers/$($m.id)-$($m.version)"
        if ((Get-FileHash "$dir/$exe").Hash -ne (Get-FileHash "target/release/$exe").Hash) {throw "Stale $exe"}
        Add-PluginFile "$dir/$exe" "$dir/$exe"
        Add-PluginFile "$dir/plugin.json" "$dir/plugin.json"
    }
} else {throw "Unknown packager for $id"}
$out=(New-Item -ItemType Directory -Path "$root/dist" -Force).FullName
$target=Join-Path $out "$id-$($pkg.version).zip"
$tmp=Join-Path $out ([guid]::NewGuid().ToString('N')+'.tmp')
try {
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
            if ($hash -ne (Get-FileHash -LiteralPath $files[$entry]).Hash) {throw "ZIP validation failed $entry"}
        }
    } finally { $archive.Dispose() }
    [IO.File]::Move($tmp,$target,$true)
    "Packed $target ($($files.Count) verified files)"
} finally {
    if (Test-Path -LiteralPath $tmp -PathType Leaf) { Remove-Item -LiteralPath $tmp }
}
