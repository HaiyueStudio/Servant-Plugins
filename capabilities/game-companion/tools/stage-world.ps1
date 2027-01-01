#requires -Version 7.4
param([switch]$RaceOnly,[switch]$FruitOnly,[switch]$ArenaOnly,[switch]$CubeOnly,[switch]$PaperOnly)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
  foreach($name in $(if ($RaceOnly) {"race"} elseif($PaperOnly){"paper"} elseif($CubeOnly){"cube"} elseif($ArenaOnly){"arena"} elseif($FruitOnly){"fruit"} else {@("maze","strike","ink","race","fruit","arena","cube","paper")})){
    $id=(Get-Content assets/$name/kit.json -Raw | ConvertFrom-Json).id
    if ($id -ne "local.$name") {throw 'unexpected release target'}
    $path=(New-Item -ItemType Directory -Force -Path "dist/game-kits/$id").FullName
    Copy-Item -LiteralPath target/release/$name-runtime.exe -Destination "$path/game-runtime.exe" -Force
    Copy-Item -LiteralPath assets/$name/kit.json,assets/source/LICENSE.txt,assets/source/ThirdPartyNoticeText.txt -Destination $path -Force
    if($name -eq "maze"){Copy-Item -LiteralPath assets/maze/assets/HYA-FONT-LICENSE.txt -Destination $path -Force}
    if($name -eq "ink"){Copy-Item -LiteralPath assets/ink/THIRD_PARTY_NOTICES.txt -Destination $path -Force}
    $code=(Get-FileHash "$path/game-runtime.exe").Hash.ToLowerInvariant()
    $kit=(Get-FileHash "$path/kit.json").Hash.ToLowerInvariant()
    $others=@(Get-Content target/pins/kit-pins.txt | Where-Object {$_ -and !($_.StartsWith("$id "))})
    Set-Content -LiteralPath target/pins/kit-pins.txt -Value ($others+"$id $code $kit") -Encoding ascii
  }
} finally {Pop-Location}
