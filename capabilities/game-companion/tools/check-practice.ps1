# Only the child process created in this test may receive window messages.
param([string]$Exe=(Join-Path $PSScriptRoot '..\dist\HaiyuePet-M05.exe'))
$ErrorActionPreference='Stop'
. "$PSScriptRoot\test-windows.ps1"
$info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $Exe).Path,'--computer')
$info.UseShellExecute=$false
$app=[Diagnostics.Process]::Start($info)
try{
    for($i=0;$i -lt 100;$i++){
        Start-Sleep -Milliseconds 80
        $app.Refresh()
        if($app.MainWindowTitle -eq '海月   /   电脑操作练习'){break}
    }
    $main=$app.MainWindowHandle
    if([PetPractice]::Read($main,$app.Id) -ne '海月   /   电脑操作练习'){throw 'Practice did not open'}
    $field=[PetPractice]::GetDlgItem($main,522)
    foreach($decision in 7,6){
        if([PetPractice]::Read($field,$app.Id) -ne ''){throw 'Unexpected write before approval'}
        Send-PracticeClick $main 523
        for($i=0;$i -lt 40;$i++){
            Start-Sleep -Milliseconds 50
            $popup=[PetPractice]::GetLastActivePopup($main)
            if($popup -ne $main -and [PetPractice]::Own($popup,$app.Id)){break}
        }
        if([PetPractice]::Read($popup,$app.Id) -ne '仅授权这一次'){throw 'Missing one-time prompt'}
        $item=[IntPtr]::Zero
        $match=$false
        while(($item=[PetPractice]::FindWindowExW($popup,$item,'Static',0)) -ne [IntPtr]::Zero){
            $message=[PetPractice]::Read($item,$app.Id)
            if($message.Contains('填写测试表单') -and $message.Contains('本次将覆盖为「你好，海月！」')){$match=$true;break}
        }
        if(!$match){throw 'Unexpected test preview'}
        Send-PracticeClick $popup $decision
        Start-Sleep -Milliseconds 2400
        $result=[PetPractice]::Read($field,$app.Id)
        if($decision -eq 7 -and $result -ne ''){throw 'Decline failed'}
        if($decision -eq 6 -and $result -ne '你好，海月！'){throw 'Readback failed'}
    }
    [void][PetPractice]::PostMessageW($main,16,0,0)
    if(!$app.WaitForExit(4000) -or $app.ExitCode -ne 0){throw 'Practice did not exit cleanly'}
    'PASS isolated --computer, two native previews, decline=empty, approve=readback, close=exit'
}finally{
    if(!$app.HasExited){$app.Kill()}
    $app.Dispose()
}

