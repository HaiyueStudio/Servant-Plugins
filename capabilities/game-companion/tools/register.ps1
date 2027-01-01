#requires -Version 7.4
# Register the trusted local build in place. No discovery scan executes binaries.
[CmdletBinding()]
param([ValidateSet('Install','Disable','Enable','Uninstall','Status')][string]$Action='Status')
$ErrorActionPreference='Stop'
$homeDir=Join-Path $env:LOCALAPPDATA 'HaiyuePet/extensions'
$active=Join-Path $homeDir 'play.json'
$disabled=Join-Path $homeDir 'play.disabled'
if ($Action -eq 'Install') {
    $exe=(Resolve-Path -LiteralPath "$PSScriptRoot/../dist/servant-play.exe").Path
    if (!(Test-Path -LiteralPath "$PSScriptRoot/../dist/capabilities/haiyue.partner/game-partner.exe")) {throw 'Missing arcade package'}
    $version=[regex]::Match((Get-Content "$PSScriptRoot/../Cargo.toml" -Raw),'(?m)^version\s*=\s*"([0-9.]+)"').Groups[1].Value
    if (!$version) {throw 'Missing version'}
    $record=[ordered]@{id='play';title='游戏陪玩';version=$version;executable=$exe;sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()}
    New-Item -ItemType Directory -Force -Path $homeDir | Out-Null
    if ((Get-Item -LiteralPath $homeDir).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Unexpected link'}
    $temp=Join-Path $homeDir ([guid]::NewGuid().ToString('N')+'.tmp')
    [IO.File]::WriteAllText($temp,($record|ConvertTo-Json -Compress),[Text.UTF8Encoding]::new($false))
    [IO.File]::Move($temp,$active,$true)
    if (Test-Path -LiteralPath $disabled) {Remove-Item -LiteralPath $disabled}
} elseif ($Action -eq 'Disable' -and (Test-Path -LiteralPath $active)) {
    [IO.File]::Move($active,$disabled)
} elseif ($Action -eq 'Enable' -and (Test-Path -LiteralPath $disabled)) {
    $reg=Get-Content -LiteralPath $disabled -Raw | ConvertFrom-Json
    if ((Get-FileHash -LiteralPath $reg.executable).Hash -ne $reg.sha256) {throw 'Build changed. Review and install again.'}
    [IO.File]::Move($disabled,$active)
} elseif ($Action -eq 'Uninstall') {
    foreach ($path in $active,$disabled) {
        if (Test-Path -LiteralPath $path -PathType Leaf) {Remove-Item -LiteralPath $path}
    }
}
if (Test-Path -LiteralPath $active) { 'play enabled' }
elseif (Test-Path -LiteralPath $disabled) { 'play disabled' }
else { 'play not registered' }
