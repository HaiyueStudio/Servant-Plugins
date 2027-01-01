#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../../../Servant/dist/HaiyuePet.exe",[switch]$Readers)
$ErrorActionPreference='Stop'
$local=$env:LOCALAPPDATA
$work=Join-Path $env:TEMP ('servant-tools-'+[guid]::NewGuid().ToString('N'))
$fx=$null
function Test-Tool([string]$text,[string]$pattern){
    $response=& "$work/HaiyuePet.exe" --extension-test tools $text 2>&1 | Out-String
    if($LASTEXITCODE -or $response -notmatch $pattern){throw "Tool response did not match $pattern $response"}
    $response.Trim()
}
Push-Location "$PSScriptRoot/.."
try{
    [void][IO.Directory]::CreateDirectory($work)
    $env:LOCALAPPDATA=$work
    Copy-Item -LiteralPath $HostExe -Destination $work
    $pkg=Get-Content package.json -Raw|ConvertFrom-Json
    [IO.Compression.ZipFile]::ExtractToDirectory("$PWD/../../dist/tools-$($pkg.version).zip",$work)
    & "$work/tools/tools/register.ps1" Install
    Test-Tool '帮助' '表格'
    Test-Tool "文档 测试记录 | 第一行 & 第二行$([char]10)## 验收" '已生成.*docx'
    Test-Tool '表格 数据 | 品名,数量; 茶,2;=1+1,9' '已生成.*xlsx'
    Test-Tool '表格 数据 | a,b; a' '未执行'
    Test-Tool '执行 whoami' '未注册'
    $lib="$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319"
    & "$lib\csc.exe" /nologo /codepage:65001 /target:winexe /platform:x64 /main:Fixture "/out:$work\fixture.exe" "/lib:$lib\WPF" /r:System.Security.dll,System.Drawing.dll,System.Windows.Forms.dll,System.Web.Extensions.dll,UIAutomationClient.dll,UIAutomationTypes.dll,WindowsBase.dll apps\Common.cs apps\Window.cs apps\Movie.cs tools\Fixture.cs
    if($LASTEXITCODE){throw 'Could not compile fixture'}
    $fx=Start-Process "$work/fixture.exe" -WindowStyle Hidden -ArgumentList ('"'+$work+'"') -PassThru
    for($i=0;$i -lt 80 -and !(Test-Path "$work/mismatch.txt");$i++){Start-Sleep -Milliseconds 100}
    if(Test-Path "$work/error.txt"){throw (Get-Content "$work/error.txt" -Raw)}
    function Read-Ticket($key){[IO.File]::ReadAllText("$work/$key.txt")}
    Test-Tool "截图 $(Read-Ticket mismatch)" '授权动作不符'
    Test-Tool "查看控件 $(Read-Ticket inspect)" '确认写入'
    Test-Tool "填写 $(Read-Ticket fill)" '已填写'
    Test-Tool "点击 $(Read-Ticket invoke)" '已调用按钮'
    Start-Sleep -Milliseconds 150
    if((Read-Ticket clicked) -cne '小鲸小枫'){throw 'Incorrect content'}
    Test-Tool "截图 $(Read-Ticket capture)" '已保存截图'
    Test-Tool "截图 $(Read-Ticket capture)" '已用过'
    Test-Tool "录屏 $(Read-Ticket record)" '已保存.*avi'
    $dir="$work/HaiyuePet/tools/output"
    if(@(Get-ChildItem $dir -File -Recurse).Count -ne 4){throw 'Incorrect output count'}
    if($Readers){
        & python -X utf8 tools/readers.py $dir
        if($LASTEXITCODE){throw 'Artifact reader failure'}
    }
    [IO.File]::AppendAllText("$work/tools/dist/ServantOffice.exe",'changed')
    Test-Tool "文档 篡改 | 检查" '工具文件已变更'
    "PASS isolated toolbox $work"
}finally{
    if($fx -and !$fx.HasExited){[void]$fx.CloseMainWindow();if(!$fx.WaitForExit(1800)){$fx.Kill()}}
    if(Test-Path "$work/tools/tools/register.ps1"){& "$work/tools/tools/register.ps1" Uninstall}
    $env:LOCALAPPDATA=$local
    Pop-Location
}
