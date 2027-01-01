#requires -Version 7.4
param([switch]$Check,[switch]$ArcadeOnly)
$ErrorActionPreference='Stop'
function Invoke-PlayCargo {
    & cargo @args
    if ($LASTEXITCODE) { throw "cargo $args failed" }
}
$oldTarget=$env:CARGO_TARGET_DIR
Push-Location "$PSScriptRoot/.."
try {
    $env:CARGO_TARGET_DIR=Join-Path $PWD 'target'
    Invoke-PlayCargo build --release --locked --bin game-partner
    & ./tools/stage-services.ps1
    if (!$ArcadeOnly) {
        Invoke-PlayCargo build --release --locked --bin relay-classic --bin relay-plus --bin calendar-runtime --bin source-runtime --bin orbit-runtime --bin maze-runtime --bin strike-runtime --bin ink-runtime --bin race-runtime --bin fruit-runtime --bin arena-runtime --bin cube-runtime --bin paper-runtime
        & ./tools/stage-providers.ps1
        & ./tools/stage-game-kits.ps1
        & ./tools/stage-source.ps1
        & ./tools/stage-orbit.ps1
        & ./tools/stage-world.ps1
    }
    if ($Check) {
        Invoke-PlayCargo fmt --check
        Invoke-PlayCargo test --release --locked --bin servant-play
    }
    Invoke-PlayCargo build --release --locked --bin servant-play
    Copy-Item -LiteralPath target/release/servant-play.exe -Destination dist -Force
    Get-FileHash dist/servant-play.exe
} finally {
    $env:CARGO_TARGET_DIR=$oldTarget
 Pop-Location }
