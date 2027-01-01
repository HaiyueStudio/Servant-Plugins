#requires -Version 7.4
param([string]$HostExe="$PSScriptRoot/../../../../Servant/target/release/haiyue-pet.exe",[switch]$Readers,[switch]$LegacyWindow)
$ErrorActionPreference='Stop'
$local=$env:LOCALAPPDATA
$work=Join-Path $env:TEMP ('servant-tools-'+[guid]::NewGuid().ToString('N'))
$fx=$null
function Test-Tool([string]$text,[string]$pattern,[switch]$UntilIdle){
    $opts=@(if($UntilIdle){"--until-idle"})
    $response=& "$work/HaiyuePet.exe" --extension-test tools $text @opts 2>&1 | Out-String
    if($LASTEXITCODE -or $response -notmatch $pattern){throw "Tool response did not match $pattern $response"}
    $response.Trim()
}
Push-Location "$PSScriptRoot/.."
try{
    [void][IO.Directory]::CreateDirectory($work)
    $env:LOCALAPPDATA=$work
    Copy-Item -LiteralPath $HostExe -Destination "$work/HaiyuePet.exe"
    $pkg=Get-Content package.json -Raw|ConvertFrom-Json
    [IO.Compression.ZipFile]::ExtractToDirectory("$PWD/../../dist/tools-$($pkg.version).zip",$work)
    & "$work/tools/tools/register.ps1" Install
    Test-Tool '帮助' '表格'
    Test-Tool "文档 测试记录 | 第一行 & 第二行$([char]10)## 验收" '已生成.*docx'
    Test-Tool '表格 数据 | 品名,数量; 茶,2;=1+1,9' '已生成.*xlsx'
    Test-Tool '表格 数据 | a,b; a' '未执行'
    Test-Tool '执行 whoami' '未注册'
    $lib="$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319"
    & "$lib\csc.exe" /nologo /codepage:65001 /target:winexe /platform:x64 /main:Fixture "/out:$work\fixture.exe" "/lib:$lib\WPF" /r:System.Security.dll,System.Drawing.dll,System.Windows.Forms.dll,System.Web.Extensions.dll,UIAutomationClient.dll,UIAutomationTypes.dll,WindowsBase.dll apps\Common.cs apps\Recent.cs apps\RecentForm.cs apps\Window.cs apps\Movie.cs apps\FormFill.cs apps\Plan.cs apps\PlanEditor.cs apps\Choice.cs apps\ChoicePicker.cs apps\Region.cs apps\Privacy.cs tools\Fixture.cs tools\MaskFixture.cs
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
    Test-Tool "填表 $(Read-Ticket badform)" '未填写'
    Test-Tool "填表 $(Read-Ticket password)" '未填写'
    Test-Tool "填表 $(Read-Ticket duplicate)" '不能重复'
    Test-Tool "填表 $(Read-Ticket duplicateName)" '控件名称有重复'
    Test-Tool "填表 $(Read-Ticket readonly)" '不可写'
    if((Read-Ticket first) -cne '小鲸小枫'){throw 'Unsafe partial fill'}
    Test-Tool "填表 $(Read-Ticket form)" '已填写并核对 2 项'
    if((Read-Ticket first) -cne '小鲸' -or (Read-Ticket second) -cne '杭州' -or (Read-Ticket clicked) -cne '小鲸小枫'){throw 'Incorrect multi-field change'}
    Test-Tool "填表 $(Read-Ticket newDuplicate)" '第 2 项复核控件身份与唯一性失败.*1/2'
    if((Read-Ticket second) -cne '杭州'){throw 'Ambiguous second field was modified'}
    Test-Tool "填写 $(Read-Ticket restoreName)" '已填写并核对 1 项'
    Test-Tool "填表 $(Read-Ticket rewrite)" '第 1 项复核写入结果失败.*2/2'
    if((Read-Ticket first) -cne '自动改写' -or (Read-Ticket clicked) -cne '小鲸小枫'){throw 'Missed field rewrite or extra submit'}
    'PASS late duplicate and dependent field rewrite detected without submitting'
    if((Read-Ticket worker) -notmatch '确认写入' -or (Read-Ticket worker) -match '测试口令'){throw "Unsafe control list or worker failure $(Read-Ticket worker)"}
    Test-Tool "截图 $(Read-Ticket revoked)" '已用过'
    Test-Tool "截图 $(Read-Ticket capture)" '已保存截图'
    Test-Tool "截图 $(Read-Ticket capture)" '已用过'
    Test-Tool "录屏 $(Read-Ticket record)" 'returned to idle.*已保存.*avi' -UntilIdle
    $dir="$work/HaiyuePet/tools/output"
    if(@(Get-ChildItem $dir -File -Recurse).Count -ne 4){throw 'Incorrect output count'}
    if($Readers){
        & python -X utf8 tools/readers.py $dir
        if($LASTEXITCODE){throw 'Artifact reader failure'}
    }
    & python -X utf8 tools/tool_api.py --window $work
    if($LASTEXITCODE){throw 'Scoped window API regression'}
    Read-Ticket privacy-ready
    $privacyArgs=@()
    if($Readers){$privacyArgs+='--pixels'}
    if($LegacyWindow){$privacyArgs+='--legacy'}
    & python -B -X utf8 tools/privacy.py $work @privacyArgs
    if($LASTEXITCODE){throw 'Headless privacy regression'}
    & python -X utf8 tools/recording.py $work
    if($LASTEXITCODE){throw 'Recorder regression'}
    [IO.File]::WriteAllText("$work/desktop","yes")
    for($i=0;$i -lt 170 -and !(Test-Path "$work/desktop.txt");$i++){Start-Sleep -Milliseconds 100}
    $report=Read-Ticket desktop
    if($report -notmatch '^PASS desktop'){throw "GUI exercise failed $report"}
    $report
    Test-Tool "截图 $(Read-Ticket masked-ui)" '含 2 处固定遮挡'
    & python -B -X utf8 tools/privacy.py $work --desktop @privacyArgs
    if($LASTEXITCODE){throw 'Desktop privacy regression'}
    [IO.File]::WriteAllText("$work/delay","yes")
    for($i=0;$i -lt 40 -and !(Test-Path "$work/busy");$i++){Start-Sleep -Milliseconds 40}
    Test-Tool "查看控件 $(Read-Ticket slow)" '未响应'
    [IO.File]::AppendAllText("$work/tools/dist/ServantOffice.exe",'changed')
    Test-Tool "文档 篡改 | 检查" '工具文件已变更'
    "PASS isolated toolbox $work"
}finally{
    if($fx -and !$fx.HasExited){[void]$fx.CloseMainWindow();if(!$fx.WaitForExit(1800)){$fx.Kill()}}
    if(Test-Path "$work/tools/tools/register.ps1"){& "$work/tools/tools/register.ps1" Uninstall}
    $env:LOCALAPPDATA=$local
    Pop-Location
}
