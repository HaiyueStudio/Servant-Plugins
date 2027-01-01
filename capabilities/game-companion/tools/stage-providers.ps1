$ErrorActionPreference='Stop'
$utf8=[Text.UTF8Encoding]::new($false)
foreach($name in 'classic','plus'){
    $entry="relay-$name.exe"
    $source=(Resolve-Path "target/release/$entry").Path
    $raw=(& $source --describe | Out-String).Trim()
    $info=$raw|ConvertFrom-Json
    if($LASTEXITCODE -ne 0 -or $info.entry -ne $entry){throw 'Manifest mismatch'}
    $dir=(New-Item -ItemType Directory -Force -Path "dist/game-providers/$($info.id)-$($info.version)").FullName
    Copy-Item -LiteralPath $source -Destination "$dir/$entry" -Force
    [IO.File]::WriteAllText("$dir/plugin.json",$raw,$utf8)
}
