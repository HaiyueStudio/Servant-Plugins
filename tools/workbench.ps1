#requires -Version 7.4
param([string]$Smoke,[switch]$Exercise)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName PresentationFramework,PresentationCore,WindowsBase
$root=(Resolve-Path "$PSScriptRoot/..").Path
Push-Location $root
try {
$ui=[Windows.Markup.XamlReader]::Parse([IO.File]::ReadAllText("$PSScriptRoot/workbench.xaml"))
foreach($name in 'DebugView','Evolve','Projects','Count','Scan','Heading','Subtitle','Play','Build','Reveal','Source','Runtime','Result','Revision','Stages','Legend','Chart','Log','State','Footer'){
    Set-Variable -Name $name -Value $ui.FindName($name)
}
function Read-Report($path){
    if(Test-Path -LiteralPath $path){Get-Content -LiteralPath $path -Raw|ConvertFrom-Json}
}
function Add-Line($panel,$msg,$color='#2A435B'){
    $t=[Windows.Controls.TextBlock]::new()
    $t.Text=$msg;$t.Foreground=$color;$t.FontSize=13;$t.Margin='0,3,0,8';$t.TextTrimming='CharacterEllipsis';$t.ToolTip=$msg
    [void]$panel.Children.Add($t)
}
function Show-Project {
    $g=$Projects.SelectedItem.Tag
    if(!$g){return}
    $id=$g.id
    $Heading.Text=$g.title
    $Subtitle.Text="$id   /   "+$(if($g.installed){'已注册工作区'}elseif($g.ready){'支持生成'}else{'仅分析'})
    $Source.Text=if($g.analysis){"$($g.analysis.files) 个文件"}elseif($g.ready){'投影解谜'}else{'未识别'}
    $Runtime.Text=if($g.installed){'Rust  ·  独立驱动'}elseif($g.ready){'可生成独立驱动'}else{'待适配'}
    $Play.Content=if($id -eq 'whale-maker'){'双人试玩'}else{'对局验收'}
    $DebugView.IsEnabled=$Evolve.IsEnabled=$g.installed -and $id -in 'whale-maker','dafeiyu'
    $Play.IsEnabled=$DebugView.IsEnabled -or $id -eq 'valley-of-light'
    $Build.Content=if($g.installed){'编译测试'}elseif($g.ready){'生成插件'}else{'查看接口'}
    $Build.IsEnabled=$true
    $dev=Read-Report "games/$id/development.json"
    $report=Read-Report "dist/forge-$id.json"
    $Stages.Children.Clear();$Chart.Children.Clear()
    $Revision.Text=if($dev){"$($dev.revisions.Count) 个版本   /   $($dev.source.Substring(0,12))"}elseif($g.ready){'源文件与模板校验'}else{'源码扫描结果'}
    $Result.Text=if($dev -and $dev.revisions[-1].observed.phase -eq 'won'){'原作双人通关'}elseif($report.status){$report.status}elseif($g.installed){'已收录'}else{'未运行'}
    foreach($v in $dev.revisions){
        $label=switch($v.cause){
            'SHORT_LANDING' {"落点差 $(-$v.margin) 格    持续 $($v.before) → $($v.after) 帧"}
            'FLAG_BLOCKED' {"触旗受阻    提前 $($v.fix.lead) 格起跳"}
            'E0308' {'修复数值类型'}
            default {if($v.observed){"双人通关    $($v.observed.ticks) 帧"}else{$v.result}}
        }
        Add-Line $Stages ("0"+$v.attempt+"     "+$label) $(if($v.cause){'#A55922'}else{'#087F70'})
    }
    if(!$dev){
        Add-Line $Stages $(if($g.ready){'已识别规则契约'}else{$g.reason})
        Add-Line $Stages ("按键    "+($g.analysis.keys -join '  '))
        Add-Line $Stages ("接口    "+($g.analysis.interfaces -join '  '))
    }
    $Legend.Text='暂无本机训练记录'
    $history=$null
    if($id -eq 'whale-maker'){
        $latest=Get-Item -LiteralPath 'evidence/p07-online/policy.json','evidence/p07-local/policy.json','evidence/p07-upgrade/policy.json','evidence/p06-online/policy.json','evidence/p06-upgrade/policy.json','evidence/p06-local/policy.json' -ErrorAction SilentlyContinue|Sort-Object LastWriteTime -Descending|Select-Object -First 1
        if($latest){$history=Read-Report $latest.FullName}
    }
    if($history){
        $Legend.Text='留出组总分   /   '+$(if($latest.Directory.Name -in 'p07-online','p07-upgrade','p06-online','p06-upgrade'){'在线安装'}else{'本地安装'})
        $rows=@($history.trials|Where-Object {$_[4] -eq 'accepted'})
        $values=@($rows[0][2])+@($rows|ForEach-Object {$_[3]})
        $max=($values|Measure-Object -Maximum).Maximum
        for($i=0;$i -lt [Math]::Min(4,$values.Count);$i++){
            $bar=[Windows.Controls.StackPanel]::new();$bar.Orientation='Horizontal';$bar.Margin='0,4,0,9'
            $l=[Windows.Controls.TextBlock]::new();$l.Width=54;$l.FontSize=13;$l.Text=if(!$i){'基线'}else{"第 $i 轮"}
            $b=[Windows.Controls.Border]::new();$b.CornerRadius='3';$b.Height=12;$b.Width=178*$values[$i]/$max
            $b.Background=if(!$i){'#ABC0D2'}else{'#1BA28E'}
            $v=[Windows.Controls.TextBlock]::new();$v.Margin='12,0,0,0';$v.Text=('{0:N0}' -f $values[$i]);$v.FontFamily='Consolas'
            foreach($item in $l,$b,$v){[void]$bar.Children.Add($item)}
            [void]$Chart.Children.Add($bar)
        }
    }elseif($id -eq 'dafeiyu' -and (Test-Path evidence/debug/dafeiyu.json)){
        $Legend.Text='搜索展开量    /    基线与训练后'
        foreach($q in (Read-Report evidence/debug/dafeiyu.json).data){
            Add-Line $Chart "第 $($q.level) 关    $($q.before)   →   $($q.expanded)     ·     $($q.actions.Length) 步" '#087F70'
        }
    }else{Add-Line $Chart '运行对局验收后查看已记录的收益。'}
    $State.Text='就绪'
    $summary=if($g.analysis){@("分析    $($g.analysis.kind)   ·   $($g.analysis.files) 个 TypeScript 文件","接口    "+($g.analysis.interfaces -join '  '))}else{@("规则    $($g.title)")}
    if($g.analysis.step){$summary=@("模型    $($g.analysis.step.file)    ·    $($g.analysis.step.name)    ·    $($g.analysis.step.hz) Hz","输入    1P   $($g.analysis.players[0].right) / $($g.analysis.players[0].jump)     2P   $($g.analysis.players[1].right) / $($g.analysis.players[1].jump)")}
    if($history){$summary+="策略    "+($history.baseline -join ' / ')+" 帧    →    "+($history.trained -join ' / ')+" 帧"}
    if($report.artifacts){$summary+="产物    "+$report.artifacts[0]}
    $Log.Text=$summary -join [Environment]::NewLine
    $Footer.Text='生成与测试仅在本机执行    ·    发布需要独立签名'
}
function Set-Projects($list){
    $prior=$Projects.SelectedItem.Tag.id
    $Projects.Items.Clear()
    foreach($g in ($list|Sort-Object @{Expression={$_.id -eq 'whale-maker'};Descending=$true},@{Expression={$_.ready};Descending=$true},id)){
        if($g.id -cnotmatch '^[a-z][a-z0-9-]{0,47}$'){continue}
        $item=[Windows.Controls.ListBoxItem]::new();$item.Tag=$g;$item.Content=$g.title;$item.ToolTip=$g.id
        [void]$Projects.Items.Add($item)
        if($g.id -eq $prior){$Projects.SelectedItem=$item}
    }
    $Count.Text="项目与候选     $($Projects.Items.Count)"
    if(!$Projects.SelectedItem){$Projects.SelectedIndex=0}
}
$Projects.Add_SelectionChanged({if($Projects.SelectedItem){Show-Project}})
$timer=[Windows.Threading.DispatcherTimer]::new()
$timer.Interval=[timespan]::FromMilliseconds(250)
function Start-JobUI($action,[string]$exe,[string[]]$arguments){
    if($script:job){return}
    $p=[Diagnostics.ProcessStartInfo]::new($exe)
    $p.WorkingDirectory=$root
    $p.UseShellExecute=$false;$p.CreateNoWindow=$true
    $p.RedirectStandardOutput=$true;$p.RedirectStandardError=$true
    $p.StandardOutputEncoding=$p.StandardErrorEncoding=[Text.Encoding]::UTF8
    foreach($arg in $arguments){$p.ArgumentList.Add($arg)}
    $child=[Diagnostics.Process]::Start($p)
    $script:job=@{name=$action;child=$child;output=$child.StandardOutput.ReadToEndAsync();error=$child.StandardError.ReadToEndAsync();start=Get-Date}
    foreach($control in $Projects,$Play,$Build,$Scan,$DebugView,$Evolve){$control.IsEnabled=$false}
    $State.Text=$action
    $Log.Text="正在运行   $action"
    $timer.Start()
}
$timer.Add_Tick({
    $j=$script:job
    if(!$j){return}
    $State.Text="$($j.name)   $([int]((Get-Date)-$j.start).TotalSeconds) s"
    if(!$j.child.HasExited){
        if($j.name -eq '生成插件'){
            $r=Read-Report "dist/forge-$($Projects.SelectedItem.Tag.id).json"
            if($r){$Log.Text=$r.steps -join '  →  '}
        }
        return
    }
    $timer.Stop()
    $script:job=$null
    $out=$j.output.Result;$err=$j.error.Result
    $script:passed=$j.child.ExitCode -eq 0
    $j.child.Dispose()
    $Projects.IsEnabled=$Scan.IsEnabled=$true
    if($script:passed -and $j.name -eq '扫描项目'){Set-Projects ($out|ConvertFrom-Json);Show-Project;return}
    if($script:passed -and $j.name -eq '生成插件'){Start-JobUI '扫描项目' node @('tools/forge.mjs','--scan');return}
    Show-Project
    $State.Text=if($script:passed){'已完成'}else{'运行失败'}
    $Log.Text=($out+[Environment]::NewLine+$err).Trim()
    $Log.ScrollToEnd()
})
$Scan.Add_Click({Start-JobUI '扫描项目' node @('tools/forge.mjs','--scan')})
$Build.Add_Click({
    $g=$Projects.SelectedItem.Tag
    if($g.installed){Start-JobUI '编译测试' pwsh @('-NoProfile','-File','tools/build-driver.ps1','-Id',$g.id)}
    elseif($g.ready){Start-JobUI '生成插件' node @('tools/forge.mjs','--game',$g.id)}
    else{Start-JobUI '查看接口' node @('tools/forge.mjs','--inspect',$g.id)}
})
$Play.Add_Click({
    $id=$Projects.SelectedItem.Tag.id
    $gate=if($id -in 'whale-maker','dafeiyu'){'tools/check-p07.ps1'}else{'tools/check-p05.ps1'}
    Start-JobUI '隔离对局验收' pwsh @('-NoProfile','-Command',"& ./tools/build-driver.ps1 -Id $id -Catalog; if (`$?) { & ./$gate } else {exit 1}")
})
$Evolve.Add_Click({
    Start-JobUI '生成候选' node @('tools/forge.mjs','--evolve',$Projects.SelectedItem.Tag.id)
})
$DebugView.Add_Click({
    $id=$Projects.SelectedItem.Tag.id
    if($id -notin 'whale-maker','dafeiyu'){return}
    Start-JobUI '采集与回放' pwsh @('-NoProfile','-STA','-File','tools/collect.ps1','-View',$id)
})
$Reveal.Add_Click({
    $g=$Projects.SelectedItem.Tag
    $folder=if($g.installed){"games/$($g.id)"}else{"../Games/games/$($g.id)"}
    Invoke-Item -LiteralPath $folder
})
$ui.Add_Closing({$timer.Stop()})
if($Smoke){
    $ui.Show()
    $Scan.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
    function Wait-UI {
        $limit=(Get-Date).AddMinutes(2)
        while($script:job){
            if((Get-Date) -gt $limit){throw 'UI job timeout'}
            $ui.Dispatcher.Invoke([Action]{},[Windows.Threading.DispatcherPriority]::ApplicationIdle)
            Start-Sleep -Milliseconds 40
        }
        if(!$script:passed){throw $Log.Text}
    }
    Wait-UI
    if($Exercise){
        $Projects.SelectedIndex=1
        $Projects.SelectedIndex=0
        $Build.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
        Wait-UI
        if($Log.Text -notmatch 'Packed'){throw $Log.Text}
        Show-Project
    }
    $ui.UpdateLayout()
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new([int]$ui.Content.ActualWidth,[int]$ui.Content.ActualHeight,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($ui.Content)
    $encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream=[IO.File]::Create($Smoke)
    try{$encoder.Save($stream)}finally{$stream.Dispose();$ui.Close()}
    "PASS workbench $($Projects.Items.Count) entries, $($Chart.Children.Count) rows, $($Stages.Children.Count) revisions"
}else{
    $ui.Add_ContentRendered({if(!$Projects.Items.Count){Start-JobUI '扫描项目' node @('tools/forge.mjs','--scan')}})
    [void]$ui.ShowDialog()
}
}finally{Pop-Location}
