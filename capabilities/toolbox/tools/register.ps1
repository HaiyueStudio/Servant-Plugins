#requires -Version 7.4
param([Parameter(Mandatory,Position=0)][ValidateSet('Install','Uninstall')][string]$Action)
$ErrorActionPreference='Stop'
$root=Join-Path $env:LOCALAPPDATA 'HaiyuePet/extensions'
$dest=Join-Path $root 'tools.json'
$exe=[IO.Path]::GetFullPath("$PSScriptRoot/../dist/servant-tools.exe")
if(Test-Path -LiteralPath $dest){
    $current=Get-Content -LiteralPath $dest -Raw|ConvertFrom-Json
    if($current.executable -ne $exe){throw 'Another installation owns /tools. Remove it from its original location first.'}
}
if($Action -eq 'Uninstall'){
    if(Test-Path -LiteralPath $dest){Remove-Item -LiteralPath $dest}
    return
}
$pkg=Get-Content -LiteralPath "$PSScriptRoot/../package.json" -Raw|ConvertFrom-Json
$reg=@{id='tools';version=$pkg.version;title='桌面工具箱';executable=$exe;sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()}
[void][IO.Directory]::CreateDirectory($root)
$tmp=Join-Path $root ([guid]::NewGuid().ToString('N')+'.tmp')
[IO.File]::WriteAllText($tmp,($reg|ConvertTo-Json -Compress))
[IO.File]::Move($tmp,$dest,$true)
