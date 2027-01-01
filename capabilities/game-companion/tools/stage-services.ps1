param([string]$Output = 'dist/capabilities',[switch]$Zip)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
 $pins = @()
 foreach($bin in 'game-partner'){
   $exe="target/release/$bin.exe"
   $line=& $exe --describe
   if($LASTEXITCODE){throw "describe $bin"}
   $m=$line|ConvertFrom-Json
   if($m.id -notin 'haiyue.partner' -or $m.entry -ne "$bin.exe"){throw "unexpected manifest"}
   $dir=Join-Path $Output $m.id
   New-Item -ItemType Directory -Path $dir -Force | Out-Null
   Copy-Item -LiteralPath $exe -Destination $dir -Force
   [IO.File]::WriteAllText((Join-Path (Resolve-Path $dir).Path 'plugin.json'),$line.Trim(),[Text.UTF8Encoding]::new($false))
   $sha=(Get-FileHash -LiteralPath "$dir/$bin.exe").Hash.ToLowerInvariant()
   $pins+=$sha
   Write-Output "$($m.id) $sha"
   if($Zip){
     $dest=Join-Path (Split-Path $Output) 'capability-packs'
     New-Item -ItemType Directory -Path $dest -Force|Out-Null
     Compress-Archive -LiteralPath $dir -DestinationPath "$dest/$($m.id)-$($m.version)-win64.zip" -Force
   }
 }
 [IO.File]::WriteAllText((Join-Path (Get-Location).Path 'target/pins/service-pins.txt'),($pins -join "`n")+"`n",[Text.UTF8Encoding]::new($false))
}finally{Pop-Location}
