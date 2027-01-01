#requires -Version 7.4
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try{
    $path=(New-Item -ItemType Directory -Force -Path dist/game-kits/local.calendar).FullName
    $exe="$path/game-runtime.exe"
    Copy-Item -LiteralPath target/release/calendar-runtime.exe -Destination $exe -Force
    $data=(& $exe --kit|Out-String).Trim()
    if($LASTEXITCODE -or ($data|ConvertFrom-Json).id -ne 'local.calendar'){throw 'kit generation failed'}
    [IO.File]::WriteAllText("$path/kit.json",$data,[Text.UTF8Encoding]::new($false))
    $code=(Get-FileHash $exe).Hash.ToLowerInvariant()
    $kit=(Get-FileHash "$path/kit.json").Hash.ToLowerInvariant()
    Set-Content -LiteralPath target/pins/kit-pins.txt -Value "local.calendar $code $kit" -Encoding ascii
}finally{Pop-Location}
