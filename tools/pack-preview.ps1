#requires -Version 7.4
# Assemble an offline kit from the existing local builds. Never copy a preview
# profile or walk repository contents. Only named, verified inputs may enter.
param([string]$HostExe="$PSScriptRoot/../../Servant/target/release/haiyue-pet.exe")
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath("$PSScriptRoot/..")
$dist="$root/dist"
$tmp="$dist/$([guid]::NewGuid().ToString('N')).tmp"
$hashes=[ordered]@{}
function Add-Payload([string]$name,[byte[]]$data,[string]$digest=''){
    if(!$data.Length -or $data.Length -gt 128MB -or $name -cnotmatch '^[A-Za-z0-9_.-]+(/[A-Za-z0-9_.-]+)*$' -or
        $name.Contains('..')){throw 'Unexpected payload name or size'}
    $actual=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($data))
    if($digest -and $actual -ne $digest){throw "Unexpected hash for $name"}
    if($name -cne 'Install.ps1'){$hashes.Add($name,$actual)}
    $method=if($name.EndsWith('.zip')){'NoCompression'}else{'Optimal'}
    $entry=$zip.CreateEntry($name,[IO.Compression.CompressionLevel]$method)
    $entry.LastWriteTime=[DateTimeOffset]::new(2000,1,1,0,0,0,[TimeSpan]::Zero)
    $stream=$entry.Open()
    try{$stream.Write($data,0,$data.Length)}finally{$stream.Dispose()}
}
function Read-Payload([string]$file){
    $f=Get-Item -LiteralPath $file -Force
    if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $f.Length -gt 128MB){
        throw 'Expected bounded file'
    }
    return ,([IO.File]::ReadAllBytes($f.FullName))
}
function Add-PinnedFile($item,[string]$base,[string]$extension){
    if($item.version -cnotmatch '^\d+\.\d+\.\d+$' -or $item.file -cne "$($item.id)-$($item.version).$extension" -or
       $item.sha256 -cnotmatch '^[A-Fa-f0-9]{64}$'){throw 'Unexpected catalog entry'}
    $path=$base+'/'+$item.file
    Add-Payload $path (Read-Payload "$root/$path") $item.sha256
}
try{
    $zip=[IO.Compression.ZipFile]::Open($tmp,'Create')
    try{
        Add-Payload 'README.txt' (Read-Payload "$PSScriptRoot/preview-readme.txt")
        Add-Payload 'HaiyuePet.exe' (Read-Payload $HostExe)
        foreach($name in 'preview.ps1','guide.ps1','guide.json','run-preview.ps1','shortcuts.ps1'){
            Add-Payload "tools/$name" (Read-Payload "$root/tools/$name")
        }
        foreach($name in 'gallery.ps1','install.ps1'){
            Add-Payload "packages/appearance-hya/$name" (Read-Payload "$root/packages/appearance-hya/$name")
        }
        $artDir='dist/appearance/repository'
        $index=Read-Payload "$root/$artDir/index.json"
        $art=[Text.Encoding]::UTF8.GetString($index)|ConvertFrom-Json
        if($art.format -ne 1 -or $art.provider.id -cne 'servant.hya' -or
           (($art.assets.id|Sort-Object) -join ',') -cne 'haiyue.maple,haiyue.whale'){throw 'Unexpected avatar selection'}
        Add-Payload "$artDir/index.json" $index
        Add-PinnedFile $art.provider $artDir 'json'
        foreach($child in $art.assets){Add-PinnedFile $child $artDir 'zip'}
        $catalog=Get-Content -LiteralPath "$dist/catalog.json" -Raw|ConvertFrom-Json
        $selected=foreach($id in 'tools','play','game.whale-maker','game.dafeiyu','game.tide-rescue'){
            $rows=@($catalog.plugins|Where-Object id -ceq $id)
            if($catalog.format -ne 1 -or $rows.Count -ne 1){throw "Expected exactly one entry for $id"}
            Add-PinnedFile $rows[0] 'dist' 'zip'
            $rows[0]
        }
        $local=[ordered]@{format=1;plugins=$selected}|ConvertTo-Json -Depth 16
        Add-Payload 'dist/catalog.json' ([Text.Encoding]::UTF8.GetBytes($local))
        $setup=Get-Content -LiteralPath "$PSScriptRoot/install-preview.ps1" -Raw
        $setup=$setup.Replace('__PAYLOAD_HASHES__',($hashes|ConvertTo-Json -Compress))
        Add-Payload 'Install.ps1' ([Text.Encoding]::UTF8.GetBytes($setup))
    }finally{$zip.Dispose()}
    $hash=(Get-FileHash -LiteralPath $tmp).Hash
    $file="$dist/Servant-P08-$($hash.Substring(0,12)).zip"
    if(Test-Path -LiteralPath $file){
        if((Get-FileHash -LiteralPath $file).Hash -cne $hash){throw 'Unexpected prior kit with the same name'}
    }else{[IO.File]::Move($tmp,$file)}
    "Packed $($hashes.Count) verified inputs + installer"
    "SHA256 $hash"
    "Kit $file"
}finally{
    if(Test-Path -LiteralPath $tmp -PathType Leaf){Remove-Item -LiteralPath $tmp -Force}
}
