#requires -Version 7.4
# Build the same isolated source list and inject the candidate tests without running a promotion.
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
$old=@{}
foreach($key in 'CARGO_HOME','RUSTUP_HOME','Path'){$old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
try {
    . "$PSScriptRoot/idle-lab.ps1"
    if(Test-Path .tools/cargo/bin/cargo.exe){
        $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
        $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    $qa=Join-Path (Get-Location) ("target/h15a-idle-"+[guid]::NewGuid().ToString("N"))
    Copy-PetSources (Get-Location).Path $qa
    Copy-Item plugins/hello/plugin.json "$qa/plugins/hello"
    Copy-Item authoring/whale-moods.png "$qa/authoring"
    Copy-Item packs/whale/bow/bow.hya "$qa/packs/whale/bow"
    cargo build --release --offline --locked --manifest-path "$qa/Cargo.toml" --target-dir "$qa/target"
    if($LASTEXITCODE){throw 'Isolated build failed'}
    Copy-Item tools/idle/acceptance.rs "$qa/src/acceptance.rs"
    Add-Content -LiteralPath "$qa/src/main.rs" -Value ([Environment]::NewLine+'#[cfg(test)] mod acceptance;')
    cargo test --release --offline --locked --manifest-path "$qa/Cargo.toml" --target-dir "$qa/target"
    if($LASTEXITCODE){throw 'Isolated tests failed'}
    "PASS $qa"
} finally {
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
