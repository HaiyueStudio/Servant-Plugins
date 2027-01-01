#requires -Version 7.4
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try{
    & cargo build --release --locked --target-dir target
    if($LASTEXITCODE){throw 'Could not build toolbox'}
    [void][IO.Directory]::CreateDirectory("$PWD/dist")
    Copy-Item -LiteralPath target/release/servant-tools.exe -Destination dist -Force
    & ./dist/servant-tools.exe --export-apps
    if($LASTEXITCODE){throw 'Could not export tools'}
    & ../../tools/pack.ps1
}finally{Pop-Location}
