#requires -Version 7.4
param([Parameter(Mandatory)][ValidatePattern('^[a-z][a-z0-9-]{0,47}$')][string]$Id,
      [switch]$Catalog,[switch]$Release)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
    $folder="games/$Id"
    $pkg=Get-Content "$folder/package.json" -Raw|ConvertFrom-Json
    if ($pkg.servant.id -cne "game.$Id" -or $pkg.servant.runtime -ne 'driver'){throw 'Standalone drivers only'}
    & node tools/validate.mjs $folder
    if ($LASTEXITCODE){throw 'Manifest validation failed'}
    Push-Location $folder
    try {
        & cargo test --locked --release --target-dir target
        if ($LASTEXITCODE){throw 'Driver tests failed'}
        & "$PSScriptRoot/pack.ps1"
    } finally {Pop-Location}
    if ($Catalog -or $Release) {
        & node tools/catalog.mjs
        if ($LASTEXITCODE){throw 'Cannot reconstruct cache. Run npm run pack:plugins on a clean checkout.'}
    }
    if ($Release) {
        . "$PSScriptRoot/../capabilities/game-companion/tools/online.ps1"
        $previous=Confirm-Release (Get-SignedRelease '')
        $current=Get-Content dist/catalog.json -Raw|ConvertFrom-Json
        $unchanged=@($previous.plugins|Where-Object id -ne "game.$Id")
        if ($current.plugins.Count -ne $unchanged.Count+1){throw 'Single driver release cannot add or remove other packages'}
        foreach ($old in $unchanged) {
            $next=$current.plugins|Where-Object id -ceq $old.id
            if (!$next -or $next.sha256 -cne $old.sha256 -or $next.file -cne $old.file){throw "Unexpected change $($old.id)"}
        }
        "PASS $($unchanged.Count) signed packages unchanged, independent driver $Id"
    }
} finally {Pop-Location}
