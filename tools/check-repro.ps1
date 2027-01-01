#requires -Version 7.4
# Exercise the generator's new MSVC profile without changing an existing signed driver.
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
    $hashes=foreach ($index in 1,2) {
        $clean=Join-Path ([IO.Path]::GetTempPath()) ('servant-clean-'+[guid]::NewGuid().ToString('N'))
        foreach($dir in 'games/whale-maker','packages','tools'){
            [void][IO.Directory]::CreateDirectory("$clean/$dir")
        }
        Copy-Item -LiteralPath games/whale-maker/src -Destination "$clean/games/whale-maker" -Recurse
        Copy-Item -LiteralPath games/whale-maker/package.json,games/whale-maker/Cargo.lock -Destination "$clean/games/whale-maker"
        Copy-Item -LiteralPath packages/plugin-sdk -Destination "$clean/packages" -Recurse
        Copy-Item -LiteralPath tools/pack.ps1,tools/manifest.mjs -Destination "$clean/tools"
        $cargo=(Get-Content tools/forge/Cargo.toml.in -Raw).Replace('@@ID@@','whale-maker')
        [IO.File]::WriteAllText("$clean/games/whale-maker/Cargo.toml",$cargo)
        Push-Location "$clean/games/whale-maker"
        try {
            & ../../tools/pack.ps1 |Out-Host
            $zip=Get-Item ../../dist/game.whale-maker-*.zip
            if (@($zip).Count -ne 1) {throw 'Expected exactly one independent ZIP'}
            (Get-FileHash $zip.FullName).Hash
        } finally {Pop-Location}
    }
    if($hashes.Count -ne 2 -or $hashes[0] -ne $hashes[1]){throw "Rebuild mismatch $hashes"}
    "PASS same toolchain, two standalone builds, matching ZIP $($hashes[0])"
} finally {Pop-Location}
