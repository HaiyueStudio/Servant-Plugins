#requires -Version 7.4
# Launch only the synthetic text helper from the disposable offline installation.
param([Parameter(Mandatory)][string]$Preview)
$ErrorActionPreference='Stop'
$parent=Join-Path $env:LOCALAPPDATA 'Servant-Preview'
if((Split-Path -Parent $Preview) -ne $parent -or !(Test-Path -LiteralPath "$Preview/profile/fixture-only")){
    throw 'Expected a test-only installation'
}
$wsh=New-Object -ComObject WScript.Shell
foreach($app in 'Guide','Pet','Gallery','Text','Office','Window','Projects','Frames'){
    $link=$wsh.CreateShortcut("$Preview\$app.lnk")
    if($link.TargetPath -ne (Join-Path $PSHOME 'pwsh.exe') -or $link.WorkingDirectory -ne $Preview -or
       !$link.Arguments.EndsWith('-File "'+"$Preview\Start.ps1"+'" -App '+$app)){
        throw "Bad shortcut $app"
    }
}
. "$Preview/guide.ps1" -Verify
$launch=Get-GuideLaunch 'Text'
$expected=[IO.Path]::GetFullPath("$Preview/tools/dist/ServantText.exe")
if($launch.WorkingDirectory -ne $Preview){throw 'Unexpected guide launch path'}
$caller=[Diagnostics.Process]::Start($launch)
$textApp=$null
try{
    for($i=0;$i -lt 120;$i++){
        $textApp=Get-Process -Name ServantText -ErrorAction SilentlyContinue |
            Where-Object {$_.Path -eq $expected} | Select-Object -First 1
        if($textApp -and $textApp.MainWindowHandle -ne 0){break}
        Start-Sleep -Milliseconds 100
    }
    if(!$textApp -or !$textApp.MainWindowHandle -or !$textApp.CloseMainWindow() -or !$textApp.WaitForExit(6000)){
        throw 'Standalone text window did not open and close'
    }
    if(!$caller.WaitForExit(5000) -or $caller.ExitCode -ne 0){throw 'Guide launch failed'}
}finally{
    if($textApp -and !$textApp.HasExited){$textApp.Kill()}
    if(!$caller.HasExited){$caller.Kill()}
    $caller.Dispose()
}
