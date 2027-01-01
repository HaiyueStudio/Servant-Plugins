#requires -Version 7.4
param([ValidateSet('whale-maker','dafeiyu')][string]$View)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
    & node tools/forge.mjs --verify
    if($LASTEXITCODE){throw 'Generated sources changed'}
    foreach($slug in 'whale-maker','dafeiyu'){
        Push-Location "games/$slug"
        try{
            & cargo rustc --release --locked --target-dir target --bin driver -- -C link-arg=/Brepro
            if($LASTEXITCODE){throw 'Build failed'}
        }finally{Pop-Location}
    }
    & node tools/trace.mjs
    if($LASTEXITCODE){throw 'Exploration failed'}
    if($View){& ./tools/debug.ps1 -Id $View}
}finally{Pop-Location}
