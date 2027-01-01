#requires -Version 7.4
param([switch]$DesktopOnly)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
$old=@{}
foreach($key in 'LOCALAPPDATA','CARGO_HOME','RUSTUP_HOME','Path'){$old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
try{
    if(Test-Path .tools/cargo/bin/cargo.exe){
        $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
        $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    $dir=Join-Path ([IO.Path]::GetTempPath()) ('pet-full-'+[guid]::NewGuid())
    $homeDir=(New-Item -ItemType Directory -Path "$dir/HaiyuePet").FullName
    [IO.File]::WriteAllText("$homeDir/h4.fixture",'depot-qa')
    $env:LOCALAPPDATA=$dir
    $test=if($DesktopOnly){'depot::acceptance::desktop_routes'}else{'depot::acceptance'}
    cargo test --release --locked --offline --bin haiyue-pet $test -- --ignored --nocapture --test-threads=1
    if($LASTEXITCODE -ne 0){throw 'Provider acceptance failed'}
}finally{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}
