#requires -Version 7.4
# The parent is a small data-only module. A child uses the standard, separately
# distributable avatar ZIP and an index entry bound to its native snapshot digest.
param([string]$OutputDir="$PSScriptRoot/../../dist/appearance/repository")
$ErrorActionPreference='Stop'
$studio=(Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$dist=[IO.Directory]::CreateDirectory([IO.Path]::GetFullPath($OutputDir)).FullName
& node "$PSScriptRoot/build.mjs"
if($LASTEXITCODE){throw 'Cannot compile appearance descriptors'}
$source="$studio/dist/appearance/provider-servant.hya.json"
$provider=Get-Content -LiteralPath $source -Raw|ConvertFrom-Json
$file="$($provider.id)-$($provider.version).json"
[IO.File]::Copy($source,"$dist/$file",$true)
$index=[ordered]@{format=1;provider=[ordered]@{id=$provider.id;version=$provider.version;file=$file;sha256=(Get-FileHash -LiteralPath "$dist/$file").Hash};assets=@()}
foreach($avatar in (Get-ChildItem -LiteralPath "$studio/avatars" -Directory|Sort-Object Name)){
    $meta=Get-Content -Raw -LiteralPath "$($avatar.FullName)/package.json"|ConvertFrom-Json
    if($meta.servant.appearance.provider -cne $provider.id){continue}
    $id=$meta.servant.id
    $file="$id-$($meta.version).zip"
    Push-Location -LiteralPath $avatar.FullName
    try{& "$studio/tools/pack.ps1" -OutputDir $dist|Out-Host}
    finally{Pop-Location}
    $binding=Get-Content -LiteralPath "$studio/dist/appearance/binding-$id.json" -Raw|ConvertFrom-Json
    $index.assets+=[ordered]@{id=$id;version=$meta.version;file=$file;sha256=(Get-FileHash -LiteralPath "$dist/$file").Hash;binding=$binding}
}
$tmp=Join-Path $dist ([guid]::NewGuid().ToString('N')+'.tmp')
[IO.File]::WriteAllText($tmp,($index|ConvertTo-Json -Depth 9))
[IO.File]::Move($tmp,"$dist/index.json",$true)
Get-FileHash -LiteralPath "$dist/index.json"|Select-Object Path,Hash
