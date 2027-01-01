#requires -Version 7.4
using namespace System.Drawing
using namespace System.Windows.Forms
using namespace System.Management.Automation

# Interactive management of a pinned, local repository. No imported asset supplies
# commands, executable code, file destinations or the identity of the current actor.
function Show-AppearanceGallery {
    param(
        [Parameter(Mandatory)][string]$ProfileDir,
        [Parameter(Mandatory)][string]$HostExe,
        [Parameter(Mandatory)][string]$Index,
        [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$IndexSha256,
        [scriptblock]$Probe,
        [scriptblock]$ConfirmIntent
    )
    $ErrorActionPreference='Stop'
    Add-Type -AssemblyName System.Windows.Forms
    [Application]::EnableVisualStyles()
    $file=Get-Item -Force -LiteralPath $Index
    if($file.Length -gt 128KB -or $file.Attributes -band [IO.FileAttributes]::ReparsePoint){throw '索引文件不符合要求'}
    $raw=[IO.File]::ReadAllBytes($file.FullName)
    if([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($raw)) -ne $IndexSha256){throw '索引摘要不一致，请重新准备预览。'}
    $repo=[Text.UTF8Encoding]::new($false,$true).GetString($raw)|ConvertFrom-Json -Depth 10
    if($repo.format -ne 1 -or $repo.provider.id -cne 'servant.hya'){throw '预览需要 servant.hya 形象插件'}
    $versions=@{'servant.hya'=$repo.provider.version}
    $names=[ordered]@{'haiyue.whale'='小鲸';'haiyue.maple'='小枫'}
    foreach($key in $names.Keys){
        $entry=@($repo.assets|Where-Object id -ceq $key)
        if($entry.Count -ne 1 -or $entry[0].binding.provider -cne 'servant.hya'){throw '小鲸或小枫缺少唯一的形象依赖'}
        $versions[$key]=$entry[0].version
    }
    foreach($ver in $versions.Values){
        if($ver -cnotmatch '^\d{1,5}\.\d{1,5}\.\d{1,5}$'){throw '无效的形象版本'}
    }
    $install=Join-Path $PSScriptRoot 'install.ps1'
    $motions=[ordered]@{
        idle='待机';wave='挥手';think='思考';ponder='沉思';play='玩耍';sleep='睡觉';eat='吃饭';pat='摸头';
        controller='玩游戏';celebrate='庆祝';praise='夸奖';typing='打字';run='跑步';lift='举起';carry='搬运';
        toss='投掷';clap='鼓掌';ready='准备';sad='难过';tap='轻点';blast='惊讶'
    }
    $states=@{ready='可用';disabled='已停用';waiting='缺少父插件';paused='父插件已停用';invalid='校验失败';legacy='旧版形象';absent='未安装'}
    $form=[Form]@{Text='形象与动作';StartPosition='CenterScreen';FormBorderStyle='FixedSingle';MaximizeBox=$false;
        ClientSize=[Size]::new(932,620);BackColor=[ColorTranslator]::FromHtml('#F1F6F9')}
    $ink=[ColorTranslator]::FromHtml('#18334B')
    $teal=[ColorTranslator]::FromHtml('#0C7369')
    $muted=[ColorTranslator]::FromHtml('#485F70')
    $red=[ColorTranslator]::FromHtml('#96423C')
    $normal=[Font]::new('Microsoft YaHei UI',10)
    $small=[Font]::new('Microsoft YaHei UI',9)
    $heading=[Font]::new('Microsoft YaHei UI',13,[FontStyle]::Bold)
    $large=[Font]::new('Microsoft YaHei UI',16,[FontStyle]::Bold)
    $form.Font=$normal
    $form.ForeColor=$ink
    function Add-ItemControl($parent,$control,$id,$caption,$x,$y,$w,$h){
        $control.Name=$id
        $control.AccessibleName=$caption
        $control.SetBounds($x,$y,$w,$h)
        $parent.Controls.Add($control)
        $control
    }
    function New-Label($parent,$id,$caption,$x,$y,$w,$h,$font=$normal,$color=$ink){
        Add-ItemControl $parent ([Label]@{Text=$caption;AutoEllipsis=$true;Font=$font;ForeColor=$color;
            TextAlign='MiddleLeft';UseMnemonic=$false}) $id $caption $x $y $w $h
    }
    function New-Button($parent,$id,$caption,$x,$y,$w,$primary=$false){
        $b=Add-ItemControl $parent ([Button]@{Text=$caption;UseMnemonic=$false;FlatStyle='Flat';Cursor=[Cursors]::Hand}) $id $caption $x $y $w 35
        $b.FlatAppearance.BorderSize=0
        $b.ForeColor=if($primary){[Color]::White}else{$ink}
        $b.BackColor=if($primary){$teal}else{[ColorTranslator]::FromHtml('#E6EFF4')}
        $b
    }
    $null=New-Label $form 'title' '形象与动作' 23 12 218 42 $large
    $active=New-Label $form 'active' '' 243 16 538 34 $normal $muted
    $refresh=New-Button $form 'refresh' '刷新状态' 793 16 115
    $parentBox=Add-ItemControl $form ([Panel]@{BackColor=[Color]::White}) 'parent' '形象运行插件' 24 67 330 178
    $childBox=Add-ItemControl $form ([Panel]@{BackColor=[Color]::White}) 'child' '角色素材包' 24 259 330 288
    $scene=Add-ItemControl $form ([Panel]@{BackColor=[Color]::White}) 'stage' '动作预览' 370 67 538 480
    $null=New-Label $parentBox 'label' '形象运行插件' 16 9 185 32 $heading
    $pState=New-Label $parentBox 'state' '' 221 10 99 29 $normal $teal
    $pVer=New-Label $parentBox 'version' '' 16 46 298 23 $normal
    $pInfo=New-Label $parentBox 'source' '' 16 71 301 39 $small $muted
    $null=New-Label $childBox 'label' '角色素材包' 16 10 155 32 $heading
    $aState=New-Label $childBox 'state' '' 175 11 145 32 $normal $teal
    $choose=Add-ItemControl $childBox ([ComboBox]@{DropDownStyle='DropDownList'}) 'actor' '素材包' 16 53 298 31
    $choose.Items.AddRange([object[]]@('小鲸    haiyue.whale','小枫    haiyue.maple'))
    $choose.SelectedIndex=0
    $aVer=New-Label $childBox 'version' '' 16 86 300 27 $normal
    $aInfo=New-Label $childBox 'source' '' 16 113 300 32 $small $muted
    function New-Commands($panel,$y){
        $buttons=@{}
        $x=16
        foreach($name in 'Install','Disable','Rollback','Remove'){
            $title=@{Install='安装';Disable='停用';Rollback='回退';Remove='卸载'}[$name]
            $buttons[$name]=New-Button $panel $name $title $x $y 69
            $x+=76
        }
        $buttons.Remove.ForeColor=$red
        $buttons
    }
    $pButtons=New-Commands $parentBox 121
    $aButtons=New-Commands $childBox 153
    $wear=New-Button $childBox 'wear' '给当前角色换装' 16 201 298 $true
    $note=New-Label $childBox 'help' '只换外观，保留当前角色的记忆和学习记录。' 16 238 303 42 $small $muted
    $motion=Add-ItemControl $scene ([ComboBox]@{DropDownStyle='DropDownList'}) 'motion' '动作' 17 17 157 31
    $motion.Items.AddRange([object[]]@($motions.Values))
    $motion.SelectedIndex=0
    $origin=New-Label $scene 'origin' '' 189 11 332 37 $normal $teal
    $picture=Add-ItemControl $scene ([PictureBox]@{BackColor=[ColorTranslator]::FromHtml('#F4F9FB')}) 'picture' 'HYA 动作画面' 17 59 504 283
    $play=New-Button $scene 'play' '暂停' 17 355 77
    $slider=Add-ItemControl $scene ([TrackBar]@{TickStyle='None';AutoSize=$false;Maximum=1}) 'time' '播放进度' 104 359 284 33
    $elapsed=New-Label $scene 'elapsed' '' 392 355 136 32 $small
    $summary=New-Label $scene 'summary' '' 17 402 501 29 $normal
    $detail=New-Label $scene 'detail' '' 17 432 501 37 $small $muted
    $status=New-Label $form 'notice' '正在读取形象插件…' 22 551 888 62 $normal $muted
    $timer=[Timer]@{Interval=25}
    $ctx=@{Registry=$null;Reel=$null;Atlas=$null;Clock=[Diagnostics.Stopwatch]::new();Offset=0.0;Frame=-1;
        Handler=$null;Pending=$null;Op='';Busy=$false;Error=$null;Note='';PreviewMode='';PreviewError=$null}
    function Get-AssetId { @($names.Keys)[$choose.SelectedIndex] }
    function Set-Notice([string]$message,[bool]$bad=$false){
        $status.Text=$message
        $status.ForeColor=if($bad){$red}else{$muted}
    }
    function Clear-Motion {
        $ctx.Clock.Reset()
        $ctx.Reel=$null
        if($ctx.Atlas){$ctx.Atlas.Dispose();$ctx.Atlas=$null}
        $ctx.Frame=-1
        $slider.Value=0
        $elapsed.Text=$summary.Text=$detail.Text=$origin.Text=''
        $picture.Invalidate()
    }
    function Set-Buttons($buttons,$version,$item,[bool]$enabled,[bool]$changeable,[bool]$canInstall){
        $buttons.Install.Enabled=$canInstall -and (!$item -or [version]$item.version -lt [version]$version)
        $buttons.Install.Text=if($item -and [version]$item.version -lt [version]$version){'升级'}else{'安装'}
        $buttons.Disable.Text=if($enabled){'停用'}else{'启用'}
        $buttons.Disable.AccessibleName=$buttons.Disable.Text
        $buttons.Install.AccessibleName=$buttons.Install.Text
        $buttons.Disable.Enabled=$changeable -and $null -ne $item
        $buttons.Remove.Enabled=$changeable -and $null -ne $item
        $buttons.Rollback.Enabled=$changeable -and $item.previous
    }
    function Set-Ready {
        $ok=!$ctx.Busy
        $refresh.Enabled=$ok
        $parentBox.Enabled=$childBox.Enabled=$ok -and $null -ne $ctx.Registry
        $choose.Enabled=$ok -and $null -ne $ctx.Registry
        $motion.Enabled=$choose.Enabled -and [bool]$ctx.PreviewMode
        $play.Enabled=$slider.Enabled=$ok -and $null -ne $ctx.Reel
        foreach($b in @($pButtons.Values)+@($aButtons.Values)+@($wear,$play)){
            $b.BackColor=if(!$b.Enabled){[ColorTranslator]::FromHtml('#F3F6F8')}elseif($b -eq $wear){$teal}else{[ColorTranslator]::FromHtml('#E1EDF3')}
        }
        $play.Text=if($ctx.Clock.IsRunning){'暂停'}else{'播放'}
        $play.AccessibleName=$play.Text
        $wear.AccessibleName=$wear.Text
    }
    function Update-View {
        $data=$ctx.Registry
        $id=Get-AssetId
        $parent=$data.providers|Where-Object id -CEQ 'servant.hya'
        $item=$data.assets|Where-Object id -CEQ $id
        $current=$data.current
        $active.Text=if($current){
            $skin=if($names.Contains($current.skin)){$names[$current.skin]}else{$current.skin}
            "当前档案  $($current.name)     /     选用外观  $skin"
        }else{'首次启动桌宠并刷新后，可为当前角色换装。'}
        $pStatus=if(!$parent){'未安装'}elseif(!$parent.valid){'校验失败'}elseif($parent.enabled){'可用'}else{'已停用'}
        $pState.Text=$pStatus
        $pVer.Text="servant.hya   $(if($parent){$parent.version})"
        $pInfo.Text="随附版本  $($versions['servant.hya'])   ·   小鲸和小枫共用"
        $aState.Text=if($item){$states[$item.state]}else{'未安装'}
        $aVer.Text="已安装  $(if($item){$item.version}else{'—'})     随附  $($versions[$id])"
        $aInfo.Text="依赖  servant.hya    ·    $pStatus"
        $managed=$item.provider -ceq 'servant.hya'
        Set-Buttons $pButtons $versions['servant.hya'] $parent ([bool]$parent.enabled) $true $true
        Set-Buttons $aButtons $versions[$id] $item ($item.state -ne 'disabled') $managed ($parent.valid -and (!$item -or $managed))
        if($item.state -eq 'disabled' -and !$parent.valid){$aButtons.Disable.Enabled=$false}
        $wear.Enabled=$managed -and $item.state -eq 'ready' -and $current -and $current.skin -cne $id
        $wear.Text=if($current.skin -ceq $id){'当前已选用'}else{'给当前角色换装'}
        $ctx.PreviewMode=if(!$item){'Sample'}elseif($managed -and $item.state -eq 'ready'){'Preview'}else{''}
        if(!$ctx.PreviewMode){$origin.Text='预览不可用';$summary.Text='请先检查形象插件和素材包的启用状态。'}
        Set-Ready
    }
    function Start-Request([string]$operation,[string]$kind='Asset'){
        if($ctx.Busy){return}
        Clear-Motion
        if($ctx.PreviewError){Set-Notice '正在重新检查所选素材…'}
        $ctx.PreviewError=$null
        $ctx.Busy=$true
        $ctx.Op=$operation
        Set-Ready
        $key=if($kind -eq 'Provider'){'servant.hya'}else{Get-AssetId}
        $argsMap=@{ProfileDir=$ProfileDir;HostExe=$HostExe;Index=$Index;IndexSha256=$IndexSha256;Kind=$kind;Id=$key;Action=$operation}
        if($operation -notin 'Status','Preview','Sample'){
            $argsMap.ExpectedRevision=$ctx.Registry.revision
        }
        if($operation -eq 'Wear'){
            $argsMap.Actor=$ctx.Registry.current.actor
            $argsMap.Outfit=$ctx.Registry.current.skin
        }
        if($operation -in 'Sample','Preview'){
            $argsMap.Motion=@($motions.Keys)[$motion.SelectedIndex]
            $origin.Text='正在校验与解码…'
        }else{Set-Notice '正在核对本机安装状态…'}
        $ctx.Handler=[PowerShell]::Create()
        $null=$ctx.Handler.AddCommand($install).AddParameters($argsMap)
        $ctx.Pending=$ctx.Handler.BeginInvoke()
    }
    function Start-Preview {
        Clear-Motion
        Update-View
        if($ctx.PreviewMode){Start-Request $ctx.PreviewMode}
    }
    function Show-Frame([int]$number){
        if(!$ctx.Reel -or $number -eq $ctx.Frame){return}
        $ctx.Frame=$number
        $slider.Value=$number
        $elapsed.Text='{0:0.00} / {1:0.00} 秒' -f ($ctx.Reel.duration*$number/$ctx.Reel.frames.Count),$ctx.Reel.duration
        $picture.Invalidate()
    }
    function Set-Motion($reel,[string]$operation){
        $key=@($motions.Keys)[$motion.SelectedIndex]
        $id=Get-AssetId
        if($reel.v -ne 1 -or $reel.action -cne $key -or $reel.id -cne $id -or $reel.duration -le 0 -or
           $reel.frames.Count -notin (2..360) -or $reel.png.Length -gt 3MB){throw '动作数据不兼容'}
        if($operation -eq 'Preview' -and $reel.version -cne ($ctx.Registry.assets|Where-Object id -ceq $id).version){
            throw '素材包已更新，请刷新后预览。'
        }
        $buffer=[IO.MemoryStream]::new([Convert]::FromBase64String($reel.png))
        try{
            $decoded=[Image]::FromStream($buffer,$false,$true)
            try{
                if($decoded.Width -ne 768 -or $decoded.Height -ne 512){throw '预览图集尺寸不正确'}
                $ctx.Atlas=[Bitmap]::new($decoded)
            }finally{$decoded.Dispose()}
        }finally{$buffer.Dispose()}
        $reel.png=$null
        $ctx.Reel=$reel
        $ctx.Offset=0.0
        $slider.Maximum=$reel.frames.Count-1
        $origin.Text="$(if($operation -eq 'Sample'){'随附样例 · 未安装'}else{'已安装快照'})    $($names[$id])  $($reel.version)"
        $kind=if($reel.fallback -contains $key){'保底动作'}else{'原生动作'}
        $summary.Text="$kind    ·    $($motions[$key])    ·    $(if($reel.looping){'循环'}else{'单次'})    ·    $($reel.frames.Count) 个采样点"
        $detail.Text=if($reel.fallback.Count){
            "使用保底动作  "+(($reel.fallback|ForEach-Object {$motions[$_]}) -join '、')
        }else{"$($reel.provider)    ·    全部 $($motions.Count) 个动作均有素材"}
        if($status.Text -eq '正在重新检查所选素材…'){Set-Notice '素材校验通过。'}
        $ctx.Clock.Restart()
        Show-Frame 0
    }
    function Receive-Operation {
        $handler=$ctx.Handler
        $op=$ctx.Op
        try{
            $answer=$handler.EndInvoke($ctx.Pending)
            if($handler.HadErrors){throw ($handler.Streams.Error|Out-String)}
            if($answer.Count -ne 1){throw '形象管理返回结果不完整'}
            $result=$answer[0]
        }finally{
            $handler.Dispose()
            $ctx.Pending=$ctx.Handler=$null
            $ctx.Busy=$false
        }
        if($op -in 'Sample','Preview'){
            Set-Motion $result $op
            Set-Ready
        }else{
            if($result.gallery_api -ne 1 -or $result.revision -cnotmatch '^[a-f0-9]{64}$'){throw '请使用支持动作预览的新版宿主。'}
            $ctx.Registry=$result
            Set-Notice $(if($op -eq 'Status'){'选择动作可查看实际播放节奏。拖动时间轴逐帧检查。'}else{
                '已保存。新版桌宠会自动同步。若正在试穿，请先结束预览。旧版可从「形象插件」菜单刷新。'
            })
            Start-Preview
        }
    }
    function Confirm-Operation([string]$command,[string]$kind){
        if($ctx.Busy){return}
        $parent=$kind -eq 'Provider'
        $id=if($parent){'servant.hya'}else{Get-AssetId}
        $record=if($parent){$ctx.Registry.providers|Where-Object id -ceq $id}else{$ctx.Registry.assets|Where-Object id -ceq $id}
        if($command -eq 'Disable' -and (($parent -and !$record.enabled) -or (!$parent -and $record.state -eq 'disabled'))){$command='Enable'}
        $label=if($parent){'形象运行插件'}else{$names[$id]+'素材包'}
        $text=switch($command){
            Install {"确认$(if($record){'升级至'}else{'安装'}) $label $($versions[$id])？"}
            Disable {"确认停用${label}？"}
            Enable {"确认启用${label}？"}
            Rollback {"确认将$label 恢复到上个版本？回退后将没有备用版本。"}
            Remove {"确认卸载$label 及其备用版本？将保留角色档案和学习记录。"}
            Wear {"将当前档案「$($ctx.Registry.current.name)」的外观换为$($names[$id])？记忆和学习范围保持不变。"}
        }
        if($parent){$text+=[Environment]::NewLine+'这个操作会影响依赖该插件的小鲸和小枫，素材包仍会保留。'}
        $decision=if($ConfirmIntent){& $ConfirmIntent $text $command $kind}else{
            [MessageBox]::Show($form,$text,'确认形象操作','OKCancel','Question','Button2') -eq 'OK'
        }
        if($decision -eq $true){Start-Request $command $kind}
    }
    $picture.add_Paint({
        param($sender,$paint)
        if(!$ctx.Atlas -or $ctx.Frame -lt 0){return}
        $frame=$ctx.Reel.frames[$ctx.Frame]
        $box=$frame.place
        $size=[Math]::Min($picture.Height-15,$picture.Width-15)
        $x=($picture.Width-$size)/2+$size*$box[0]
        $y=($picture.Height-$size)/2+$size*$box[1]
        $target=[RectangleF]::new($x,$y,$size*$box[2],$size*$box[3])
        $uv=$frame.uv
        $source=[RectangleF]::new($uv[0]*768,$uv[1]*512,$uv[2]*768,$uv[3]*512)
        $paint.Graphics.InterpolationMode=[Drawing2D.InterpolationMode]::HighQualityBilinear
        $paint.Graphics.PixelOffsetMode=[Drawing2D.PixelOffsetMode]::Half
        $paint.Graphics.DrawImage($ctx.Atlas,$target,$source,[GraphicsUnit]::Pixel)
    })
    $play.add_Click({
        if($ctx.Clock.IsRunning){$ctx.Clock.Stop()}
        else{
            if($ctx.Frame -eq $slider.Maximum){$ctx.Offset=0.0;$ctx.Clock.Reset();Show-Frame 0}
            $ctx.Clock.Start()
        }
        Set-Ready
    })
    $slider.add_Scroll({
        if(!$ctx.Reel){return}
        $ctx.Clock.Reset()
        $ctx.Offset=$slider.Value*$ctx.Reel.duration/$ctx.Reel.frames.Count
        Show-Frame $slider.Value
        Set-Ready
    })
    $motion.add_SelectedIndexChanged({if(!$ctx.Busy){Start-Preview}})
    $choose.add_SelectedIndexChanged({if(!$ctx.Busy){Start-Preview}})
    $refresh.add_Click({Start-Request 'Status'})
    foreach($b in $pButtons.Values){$b.add_Click({param($sender,$event) Confirm-Operation $sender.Name 'Provider'})}
    foreach($b in $aButtons.Values){$b.add_Click({param($sender,$event) Confirm-Operation $sender.Name 'Asset'})}
    $wear.add_Click({Confirm-Operation 'Wear' 'Asset'})
    $timer.add_Tick({
        try{
            if($ctx.Pending -and $ctx.Pending.IsCompleted){
                try{Receive-Operation}
                catch{
                    if($ctx.Op -notin 'Sample','Preview' -or !$ctx.Registry){throw}
                    # Keep the other character and plugin controls usable even
                    # when a local preview archive has been lost or corrupted.
                    $ctx.PreviewError=$_.Exception.Message
                    Clear-Motion
                    $origin.Text='预览不可用'
                    $summary.Text='请核对素材包完整性，或切换到另一个角色。'
                    $aButtons.Install.Enabled=$false
                    $wear.Enabled=$false
                    Set-Ready
                    Set-Notice ("预览失败。"+$ctx.PreviewError) $true
                }
            }
            if($ctx.Clock.IsRunning -and $ctx.Reel){
                $now=$ctx.Clock.Elapsed.TotalSeconds+$ctx.Offset
                $duration=$ctx.Reel.duration
                if(!$ctx.Reel.looping -and $now -ge $duration){
                    $ctx.Clock.Stop()
                    Show-Frame $slider.Maximum
                    Set-Ready
                }else{
                    Show-Frame ([Math]::Floor(($now%$duration)*$ctx.Reel.frames.Count/$duration))
                }
            }
            if($Probe -and !$ctx.Busy){& $Probe $form $ctx}
        }catch{
            $message=$_.Exception.Message
            if($Probe){$ctx.Error=$_;$timer.Stop();$form.Close();return}
            Clear-Motion
            $ctx.Registry=$null
            $ctx.PreviewMode=''
            $ctx.Busy=$false
            $active.Text='状态待刷新'
            Set-Ready
            Set-Notice ("操作失败，请刷新。"+$message) $true
        }
    })
    $form.add_Shown({Start-Request 'Status';$timer.Start()})
    $form.add_FormClosing({param($sender,$e)
        if($ctx.Busy){$e.Cancel=$true;Set-Notice '请稍候，正在完成本次操作。'}
    })
    try{
        if($Probe){$form.Opacity=0;$form.ShowInTaskbar=$false}
        $null=$form.ShowDialog()
        if($ctx.Error){throw $ctx.Error}
    }finally{
        $timer.Dispose()
        if($ctx.Atlas){$ctx.Atlas.Dispose()}
        if($ctx.Handler){$ctx.Handler.Dispose()}
        $form.Dispose()
        foreach($font in @($normal,$small,$heading,$large)){$font.Dispose()}
    }
}
