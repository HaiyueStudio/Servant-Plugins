#requires -Version 7.4
param([Parameter(Mandatory)][string]$Preview)
$ErrorActionPreference='Stop'
$path=(Resolve-Path -LiteralPath $Preview).Path
$launcher=Join-Path $path 'Start.ps1'
if(!(Test-Path -LiteralPath $launcher)){throw 'Preview entry missing'}
$shell=New-Object -ComObject WScript.Shell
foreach($app in 'Pet','Gallery','Window','Frames','Office','Projects','Text','Guide'){
    $link=$shell.CreateShortcut((Join-Path $path "$app.lnk"))
    $link.TargetPath=(Get-Command pwsh.exe -CommandType Application|Select-Object -First 1).Source
    $extra=if($app -eq 'Guide'){' -STA'}else{''}
    $link.Arguments='-NoProfile'+$extra+' -WindowStyle Hidden -File "'+$launcher+'" -App '+$app
    $link.WorkingDirectory=$path
    $icon=if($app -eq 'Frames'){'Window'}else{$app}
    $link.IconLocation=if($app -in 'Pet','Gallery','Guide'){"$path\HaiyuePet.exe,0"}else{"$path\tools\dist\Servant$icon.exe,0"}
    $link.Save()
}
