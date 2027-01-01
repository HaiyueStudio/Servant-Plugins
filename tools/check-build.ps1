#requires -Version 7.4
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
$catalog=Get-Content "$root/dist/catalog.json" -Raw|ConvertFrom-Json
$output=Join-Path ([IO.Path]::GetTempPath()) ('servant-rebuild-'+[guid]::NewGuid().ToString('N'))
$old=$env:SERVANT_PREBUILT
try {
    $env:SERVANT_PREBUILT=$null
    foreach ($slug in 'pong','rubiks-cube','orbital-relay','tide-rescue','valley-of-light') {
        $p=$catalog.plugins|Where-Object id -eq "game.$slug"
        Push-Location "$root/games/$slug"
        try {& "$PSScriptRoot/pack.ps1" -OutputDir $output} finally {Pop-Location}
        if ((Get-FileHash "$output/$($p.file)").Hash -ne $p.sha256) {throw "Single build differs from release for $slug"}
        "PASS standalone $slug"
    }
    $p=$catalog.plugins|Where-Object id -eq 'play'
    $archive=[IO.Compression.ZipFile]::OpenRead("$root/dist/$($p.file)")
    try {
        foreach ($entry in $archive.Entries) {
            if ($entry.FullName -cnotmatch '^play/(tools/(online\.ps1|setup\.ps1|center\.ps1|register\.ps1|check-extension\.ps1|adapters\.ps1|kit-pins\.txt)|Cargo\.toml|dist/(servant-play\.exe|capabilities/haiyue\.partner/(game-partner\.exe|plugin\.json)))$') {throw "Unexpected core file $entry"}
        }
    } finally {$archive.Dispose()}
    'PASS play contains only shared components'
} finally {$env:SERVANT_PREBUILT=$old}
