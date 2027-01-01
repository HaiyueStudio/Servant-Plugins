#requires -Version 7.4
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
    $id=(Get-Content assets/orbit/kit.json -Raw | ConvertFrom-Json).id
    if ($id -ne 'local.glass') {throw 'unexpected release target'}
    $path=(New-Item -ItemType Directory -Force -Path "dist/game-kits/$id").FullName
    Copy-Item -LiteralPath target/release/orbit-runtime.exe -Destination "$path/game-runtime.exe" -Force
    Copy-Item -LiteralPath assets/orbit/kit.json,assets/source/LICENSE.txt,assets/source/ThirdPartyNoticeText.txt -Destination $path -Force
    $code=(Get-FileHash "$path/game-runtime.exe").Hash.ToLowerInvariant()
    $kit=(Get-FileHash "$path/kit.json").Hash.ToLowerInvariant()
    $others=@(Get-Content target/pins/kit-pins.txt | Where-Object {$_ -and !($_.StartsWith("$id "))})
    Set-Content -LiteralPath target/pins/kit-pins.txt -Value ($others+"$id $code $kit") -Encoding ascii
} finally {Pop-Location}
