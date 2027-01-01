#requires -Version 7.4
Push-Location "$PSScriptRoot/.."
try {
$ErrorActionPreference='Stop'
$dest=[IO.Path]::GetFullPath('target/h15a-history')
foreach($ver in '0.37.0','0.38.0'){
 $zipPath=(Resolve-Path "dist/HaiyuePetMini-$ver-Windows-x64.zip").Path
 $label=if($ver -eq '0.37.0'){'H14'}else{'H15'}
 if(!(Select-String -Path "dist/$label-SHA256.txt" -SimpleMatch -Quiet -Pattern ((Get-FileHash $zipPath).Hash+'  '+[IO.Path]::GetFileName($zipPath)))){throw 'old archive hash'}
 $zip=[IO.Compression.ZipFile]::OpenRead($zipPath)
 try{foreach($game in 'arena','cube','paper'){
   $entry=$zip.GetEntry("game-kits/local.$game/game-runtime.exe")
   if(!$entry){if($label -eq 'H14' -and $game -eq 'paper'){continue};throw "Missing $label $game"}
   $d=New-Item -ItemType Directory -Path "$dest/$label/$game" -Force
   [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,"$d/game-runtime.exe",$true)
   "PASS $label $game $((Get-FileHash "$d/game-runtime.exe").Hash)"
 }}finally{$zip.Dispose()}
}
$archive=Get-Item dist/Haiyue-Game-SDK-0.38.0.zip
if(!(Select-String -Quiet -SimpleMatch -Path dist/H15-SHA256.txt -Pattern ((Get-FileHash $archive).Hash+'  '+$archive.Name))){throw 'old SDK hash'}
$zip=[IO.Compression.ZipFile]::OpenRead($archive.FullName)
try{
    foreach($f in 'arena-lab.js','squad.js'){
        [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry("tools/$f"),"$dest/H15/$f",$true)
    }
}finally{$zip.Dispose()}
} finally {Pop-Location}
