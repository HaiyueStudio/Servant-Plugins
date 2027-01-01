#requires -Version 7.4
# Prevent a partial build from advertising kits which play will reject on install.
param([Parameter(Mandatory)][string]$Catalog)
$ErrorActionPreference='Stop'
$Dist=Split-Path -LiteralPath $Catalog
$plugins=(Get-Content -LiteralPath $Catalog -Raw | ConvertFrom-Json).plugins
$play=$plugins | Where-Object id -ceq 'play'
$zip=[IO.Compression.ZipFile]::OpenRead((Join-Path $Dist $play.file))
try {
    $entry=$zip.GetEntry('play/tools/kit-pins.txt')
    if (!$entry -or $entry.Length -gt 65536) {throw 'Missing play kit pins'}
    $reader=[IO.StreamReader]::new($entry.Open())
    try {$pins=$reader.ReadToEnd().Trim() -split '\r?\n'} finally {$reader.Dispose()}
} finally {$zip.Dispose()}
foreach ($kit in $plugins | Where-Object runtime -ceq 'kit') {
    $zip=[IO.Compression.ZipFile]::OpenRead((Join-Path $Dist $kit.file))
    try {
        $pair=@($kit.driver)
        foreach($item in 'game-runtime.exe','kit.json') {
            $entry=$zip.GetEntry("$($kit.id)/$item")
            if (!$entry -or $entry.Length -gt 240MB) {throw "Invalid kit file $item"}
            $stream=$entry.Open()
            try {$pair+=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))}
            finally {$stream.Dispose()}
        }
        if (($pair -join ' ') -notin $pins) {
            throw "Game kit $($kit.file) and $($play.file) are from different builds. Run npm run pack:plugins."
        }
    } finally {$zip.Dispose()}
}
