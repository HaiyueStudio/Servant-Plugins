#requires -Version 7.4
# Integration check for local release archives built by this checkout.
param([string]$HostExe="$PSScriptRoot/../../Servant/dist/HaiyuePet.exe")
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$hostPath=(Resolve-Path -LiteralPath $HostExe).Path
$sha=(Get-FileHash -LiteralPath $hostPath).Hash
$dist=(Resolve-Path -LiteralPath "$PSScriptRoot/../dist").Path
$catalog=Get-Content -Raw -LiteralPath "$dist/catalog.json" | ConvertFrom-Json
if ($catalog.format -ne 1 -or $catalog.plugins.Count -lt 4) {throw 'Incomplete catalog. Run npm run pack:plugins'}
$work=(New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ('servant-p03-'+[guid]::NewGuid().ToString('N')))).FullName
$exe=Join-Path $work 'HaiyuePet.exe'
Copy-Item -LiteralPath $hostPath -Destination $exe
$prior=@($env:TEMP,$env:TMP,$env:LOCALAPPDATA)
try {
    $env:LOCALAPPDATA=(New-Item -ItemType Directory -Path "$work/profile").FullName
    $env:TEMP=$env:TMP=(New-Item -ItemType Directory -Path "$work/tmp").FullName
    foreach ($plugin in $catalog.plugins) {
        $id=$plugin.id
        if ($id -cnotmatch '^[a-z0-9_.-]+$' -or $plugin.version -notmatch '^\d+\.\d+\.\d+$' -or
            $plugin.file -cne "$id-$($plugin.version).zip") {throw 'Invalid artifact name'}
        $path=Join-Path $dist $plugin.file
        if ((Get-FileHash -LiteralPath $path).Hash -ne $plugin.sha256 -or (Get-Item -LiteralPath $path).Length -ne $plugin.bytes) {throw "Bad archive $id"}
        if ($plugin.kind -eq 'game') {continue}
        $folder=if ($plugin.kind -eq 'avatar') { "$work/avatars" } else { "$work/extensions" }
        [IO.Compression.ZipFile]::ExtractToDirectory($path,$folder)
    }
    foreach ($phase in 'install','motion','reopen','restore','safe') {
        if ($phase -eq 'safe') {$env:TEMP=$env:TMP=(New-Item -ItemType Directory -Path "$work/safe").FullName}
        $options=@('--avatar-qa',$phase)
        if ($phase -eq 'safe') { $options+='--safe-avatars' }
        $result=& $exe @options 2>&1 | ForEach-Object { $_.ToString() }
        if ($LASTEXITCODE -or !($result -match '^PASS avatar')) {throw "Failed $phase $result"}
        "PASS avatar $phase"
    }
    & "$work/extensions/play/tools/check-extension.ps1" -HostExe $exe -Catalog "$dist/catalog.json" -Sha256 (Get-FileHash "$dist/catalog.json").Hash
    if ((Get-FileHash -LiteralPath $exe).Hash -ne $sha -or (Get-FileHash -LiteralPath $hostPath).Hash -ne $sha) {throw 'Host modified'}
    "PASS packaged plugins. Test files and profiles in $work"
} finally {
    $env:TEMP,$env:TMP,$env:LOCALAPPDATA=$prior
}
