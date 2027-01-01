#requires -Version 7.4
param([Parameter(Mandatory,Position=0)][ValidateSet('Install','Uninstall')][string]$Action)
$ErrorActionPreference='Stop'
$root=Join-Path $env:LOCALAPPDATA 'HaiyuePet/extensions'
$dest=Join-Path $root 'tools.json'
$exportFile=Join-Path $root 'tools.reply'
$exe=[IO.Path]::GetFullPath("$PSScriptRoot/../dist/servant-tools.exe")
if(Test-Path -LiteralPath $dest){
    $current=Get-Content -LiteralPath $dest -Raw|ConvertFrom-Json
    if($current.executable -ne $exe){throw 'Another installation owns /tools. Remove it from its original location first.'}
}
if($Action -eq 'Uninstall'){
    if(Test-Path -LiteralPath $exportFile){
        $link=Get-Content -LiteralPath $exportFile -Raw|ConvertFrom-Json
        if($link.sha256 -ceq $current.sha256){Remove-Item -LiteralPath $exportFile}
    }
    if(Test-Path -LiteralPath $dest){Remove-Item -LiteralPath $dest}
    return
}
$pkg=Get-Content -LiteralPath "$PSScriptRoot/../package.json" -Raw|ConvertFrom-Json
$reg=@{id='tools';version=$pkg.version;title='桌面工具箱';executable=$exe;sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()}
$export=& $exe --export-formats | ConvertFrom-Json
if($LASTEXITCODE -or $export.api -ne 1 -or $export.formats.Count -ne 2){throw 'Missing export formats'}
$binding=@{api=1;id=$reg.id;version=$reg.version;sha256=$reg.sha256;formats=$export.formats}
[void][IO.Directory]::CreateDirectory($root)
$tmp=Join-Path $root ([guid]::NewGuid().ToString('N')+'.tmp')
[IO.File]::WriteAllText($tmp,($reg|ConvertTo-Json -Compress))
[IO.File]::Move($tmp,$dest,$true)
[IO.File]::WriteAllText($tmp,($binding|ConvertTo-Json -Depth 6 -Compress))
[IO.File]::Move($tmp,$exportFile,$true)
