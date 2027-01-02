#requires -Version 7.4
using namespace System.Windows.Forms
using namespace System.Drawing
# Example text is never passed to the launcher. Only fixed local app names are accepted.
param([switch]$Verify,[string]$Snapshot)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
[Application]::EnableVisualStyles()
$cards=Get-Content -LiteralPath "$PSScriptRoot/guide.json" -Raw -Encoding utf8 | ConvertFrom-Json
if(!$cards.Count){throw 'Missing guide entries'}
$entries=[ordered]@{}
$apps=@{Pet='桌宠';Gallery='形象画廊';Window='窗口助手';Frames='录屏预览';Office='办公助手';Projects='项目授权';Text='文本助手'}
$startFile=Join-Path $PSScriptRoot 'Start.ps1'
$canLaunch=Test-Path -LiteralPath $startFile -PathType Leaf
function Get-GuideLaunch([string]$name){
    if($name -cnotin $apps.Keys -or !$canLaunch){throw 'No matching local app'}
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.FileName=Join-Path $PSHOME 'pwsh.exe'
    $info.UseShellExecute=$false
    $info.WorkingDirectory=$PSScriptRoot
    $info.CreateNoWindow=$true
    $info.WindowStyle='Hidden'
    foreach($arg in '-NoProfile','-STA','-WindowStyle','Hidden','-File',$startFile,'-App',$name){
        $info.ArgumentList.Add($arg)
    }
    $info
}
foreach($item in $cards){
    if($item.app -isnot [string] -or $item.app -cnotin $apps.Keys -or
        !$item.title -or !$item.steps -or !$item.note -or !$item.group -or !$item.examples.Count){
        throw 'Invalid guide entry'
    }
    foreach($sample in $item.examples){
        if($sample -isnot [string] -or $sample -cnotmatch '^/(tools|play) [^\p{C}]{1,150}\z'){
            throw 'Expected a single-line example'
        }
    }
    $entries.Add("$($item.group)    $($item.title)",$item)
}

$window=[Form]::new()
$window.Text='Servant   ·   使用指南'
$window.StartPosition='CenterScreen'
$window.AutoScaleMode='None'
$window.FormBorderStyle='FixedSingle'
$window.MaximizeBox=$false
$window.KeyPreview=$true
$area=[Screen]::PrimaryScreen.WorkingArea
$scale=[Math]::Min($window.DeviceDpi / 96.0,[Math]::Min(($area.Width-32)/910,($area.Height-62)/590))
function Units([int]$n){[int]($scale*$n)}
function Typeface([int]$n,[string]$style='Regular'){
    [Font]::new('Microsoft YaHei UI',[single](Units $n),[FontStyle]$style,[GraphicsUnit]::Pixel)
}
$ink=[ColorTranslator]::FromHtml('#173450')
$accent=[ColorTranslator]::FromHtml('#006C68')
$muted=[ColorTranslator]::FromHtml('#50687B')
$light=[ColorTranslator]::FromHtml('#EEF5F7')
$window.BackColor=$light
$window.ForeColor=$ink
$window.ClientSize=[Size]::new((Units 910),(Units 590))
$window.Font=Typeface 15
function Add-GuideControl($parent,$control,[int]$x,[int]$y,[int]$width,[int]$height,[string]$name){
    $control.AccessibleName=$name
    $control.SetBounds((Units $x),(Units $y),(Units $width),(Units $height))
    $parent.Controls.Add($control)
    $control
}
function Add-GuideLabel($parent,$x,$y,$width,$height,$text,$size,$color=$ink,$style='Regular'){
    $c=Add-GuideControl $parent ([Label]::new()) $x $y $width $height $text
    $c.UseMnemonic=$false
    $c.Text=$text
    $c.Font=Typeface $size $style
    $c.ForeColor=$color
    $c
}
function Add-GuideButton($parent,$x,$y,$width,$text,$primary){
    $b=Add-GuideControl $parent ([Button]::new()) $x $y $width 36 $text
    $b.Text=$text
    $b.FlatStyle='Flat'
    $b.FlatAppearance.BorderSize=0
    $b.Cursor=[Cursors]::Hand
    $b.BackColor=if($primary){$accent}else{[Color]::White}
    $b.ForeColor=if($primary){[Color]::White}else{$ink}
    $b
}
$null=Add-GuideLabel $window 24 20 290 35 'Servant   /   使用指南' 23 $ink Bold
$null=Add-GuideLabel $window 24 71 42 28 '搜索' 15 $muted
$search=Add-GuideControl $window ([TextBox]::new()) 68 68 168 31 '搜索任务'
$search.PlaceholderText='任务、指令或应用'
$search.AccessibleDescription='按 Ctrl+F 定位，输入关键词即时筛选'
$search.MaxLength=120
$clear=Add-GuideButton $window 244 63 62 '清空' $false
$list=Add-GuideControl $window ([ListBox]::new()) 25 114 281 428 '任务列表'
$list.BorderStyle='None'
$list.IntegralHeight=$false
$list.HorizontalScrollbar=$true
$list.DrawMode='OwnerDrawFixed'
$list.ItemHeight=Units 34
$list.Add_DrawItem({
    param($sender,$e)
    if($e.Index -lt 0){return}
    $selected=($e.State -band [DrawItemState]::Selected) -ne 0
    $back=if($selected){$accent}else{[Color]::White}
    $fore=if($selected){[Color]::White}else{$ink}
    $brush=[SolidBrush]::new($back)
    try{$e.Graphics.FillRectangle($brush,$e.Bounds)}finally{$brush.Dispose()}
    $box=$e.Bounds
    $box.Inflate(-(Units 10),0)
    [TextRenderer]::DrawText($e.Graphics,[string]$sender.Items[$e.Index],$e.Font,$box,$fore,
        [TextFormatFlags]'SingleLine,VerticalCenter,EndEllipsis,NoPrefix')
    $e.DrawFocusRectangle()
})
$count=Add-GuideLabel $window 25 553 300 28 '' 13 $muted
$panel=Add-GuideControl $window ([Panel]::new()) 326 22 559 546 '任务说明'
$panel.BackColor=[Color]::White
$source=Add-GuideLabel $panel 24 22 342 25 '' 15 $accent Bold
$open=Add-GuideButton $panel 382 13 151 '打开应用' $true
$open.AccessibleDescription='只打开当前主题对应的预览应用，不发送示例或授予权限。'
$title=Add-GuideLabel $panel 23 55 510 43 '' 25 $ink Bold
$steps=Add-GuideLabel $panel 24 103 510 100 '' 17
$note=Add-GuideLabel $panel 24 209 510 80 '' 15 $muted
$null=Add-GuideLabel $panel 24 302 490 24 '选择示例，核对后粘贴给桌宠' 15 $accent Bold
$choices=Add-GuideControl $panel ([ComboBox]::new()) 26 336 507 32 '示例名称'
$choices.DropDownStyle='DropDownList'
$example=Add-GuideControl $panel ([TextBox]::new()) 26 378 507 79 '可复制的示例文本'
$example.Multiline=$true
$example.ReadOnly=$true
$example.BackColor=$light
$example.BorderStyle='None'
$example.ScrollBars='Vertical'
$copy=Add-GuideButton $panel 26 482 121 '复制示例' $false
$copy.BackColor=$light
$copy.ForeColor=$accent
$feedback=Add-GuideLabel $panel 162 490 378 48 '' 14 $muted

function Update-GuideExample {
    $copy.Enabled=$choices.SelectedIndex -ge 0 -and $list.SelectedIndex -ge 0
    $example.Text=if($copy.Enabled){$entries[$list.SelectedItem].examples[$choices.SelectedIndex]}else{''}
    $feedback.Text=if($copy.Enabled){'只复制文字，不执行指令。'}else{''}
}
function Update-GuideTopic {
    $open.Enabled=$false
    $open.BackColor=$light
    $open.Text=$open.AccessibleName='打开应用'
    $choices.Items.Clear()
    if($list.SelectedIndex -lt 0){
        $source.Text='本地指南'
        $title.Text='没有找到相关任务'
        $steps.Text='试试「录屏」「文档」「换装」或「陪玩」，也可清空搜索查看全部任务。'
        $note.Text=''
        Update-GuideExample
        return
    }
    $card=$entries[$list.SelectedItem]
    $source.Text="$($card.group)    /    $($card.app).lnk"
    $open.Text=$open.AccessibleName='打开'+$apps[$card.app]
    $open.Enabled=$canLaunch
    $open.BackColor=if($canLaunch){$accent}else{$light}
    $title.Text=$card.title
    $steps.Text=$card.steps
    $note.Text=$card.note
    foreach($sample in $card.examples){
        $caption=($sample -split ' ' | Select-Object -First 2) -join ' '
        if($caption -eq '/tools 最近成果'){$caption=$sample}
        [void]$choices.Items.Add($caption)
    }
    $choices.SelectedIndex=0
    Update-GuideExample
}
function Update-GuideSearch {
    $term=$search.Text.Trim()
    $list.BeginUpdate()
    try {
        $list.Items.Clear()
        $matchApp=$term -in $apps.Keys -or $term -in $apps.Values
        foreach($key in $entries.Keys){
            $c=$entries[$key]
            if($matchApp -and $term -notin $c.app,$apps[$c.app]){continue}
            $haystack=($key,$c.app,$apps[$c.app],$c.steps,$c.note,($c.examples -join ' ')) -join ' '
            if($haystack.Contains($term,[StringComparison]::OrdinalIgnoreCase)){
                [void]$list.Items.Add($key)
            }
        }
        if($list.Items.Count){$list.SelectedIndex=0}
        $count.Text="$($list.Items.Count) 项任务    ·    Ctrl+F 搜索    ·    Esc 清空"
        Update-GuideTopic
    }finally{$list.EndUpdate()}
}
$clear.Add_Click({$search.Clear();$search.Focus()|Out-Null})
$choices.Add_SelectedIndexChanged({Update-GuideExample})
$list.Add_SelectedIndexChanged({Update-GuideTopic})
$search.Add_TextChanged({Update-GuideSearch})
$open.Add_Click({
    if($Verify -or !$canLaunch -or $list.SelectedIndex -lt 0){return}
    $card=$entries[$list.SelectedItem]
    try{
        $proc=[Diagnostics.Process]::Start((Get-GuideLaunch $card.app))
        $proc.Dispose()
        $feedback.Text='已请求打开'+$apps[$card.app]+'，没有发送示例。'
    }catch{$feedback.Text='无法启动，请检查预览文件是否完整。'}
})
$copy.Add_Click({
    if($Verify -or !$example.Text){return}
    try{
        [Clipboard]::SetText($example.Text)
        $feedback.Text='已复制。发送前请核对角色和项目。'
    }catch{$feedback.Text='无法复制，请选中文字后按 Ctrl+C。'}
})
$window.Add_Shown({[void]$list.Focus()})
$window.Add_KeyDown({
    param($sender,$e)
    if(($e.Control -and $e.KeyCode -eq 'F') -or $e.KeyCode -eq 'Escape'){
        if($e.KeyCode -eq 'Escape'){$search.Clear()}
        [void]$search.Focus()
        $search.SelectAll()
        $e.SuppressKeyPress=$true
    }
})
try{
    Update-GuideSearch
    if(!$Verify){
        [void]$window.ShowDialog()
        return
    }
    # Exercise only these controls. No desktop capture, clipboard or profile.
    if($Snapshot){
        $window.ShowInTaskbar=$false
        $window.StartPosition='Manual'
        $window.Location=[Point]::new(-32000,-32000)
        $window.Show()
        [Application]::DoEvents()
    }
    $index=0
    foreach($c in $cards){
        $list.SelectedIndex=$index
        if($title.Text -cne $c.title -or $choices.Items.Count -ne $c.examples.Count){throw 'Wrong guide entry'}
        if($open.Enabled -ne $canLaunch -or $open.Text -cne ('打开'+$apps[$c.app])){throw 'Wrong launcher state'}
        if($canLaunch){
            $launch=Get-GuideLaunch $c.app
            if($launch.ArgumentList.Count -ne 8 -or $launch.ArgumentList[5] -cne $startFile -or
                $launch.ArgumentList[7] -cne $c.app -or $launch.UseShellExecute){throw 'Unexpected launcher arguments'}
        }
        foreach($label in $source,$title,$steps,$note){
            $fit=$label.GetPreferredSize([Size]::new($label.Width,0))
            if($fit.Height -gt $label.Height){throw "Guide text clipped: $($label.Text)"}
        }
        for($i=0;$i -lt $c.examples.Count;$i++){
            $choices.SelectedIndex=$i
            if(!$copy.Enabled -or $example.Text -cne $c.examples[$i]){throw 'Example mismatch'}
        }
        $index++
    }
    $search.Text='[.*]'
    if($list.Items.Count -or $example.Text -or $copy.Enabled -or $open.Enabled){throw 'Stale guide selection'}
    $search.Text='mcp'
    if($list.Items.Count -ne 1 -or $source.Text -notmatch 'Projects'){throw 'Cannot find project help'}
    $search.Text='办公助手'
    if($list.Items.Count -lt 6 -or $source.Text -notmatch 'Office'){throw 'Missing Office routes'}
    $search.Text='录屏'
    if($list.Items.Count -lt 2){throw 'Missing recorder help'}
    foreach($bad in 'Pet -App Office','Guide','../Pet','pet',''){
        $blocked=$false
        try{$null=Get-GuideLaunch $bad}catch{$blocked=$true}
        if(!$blocked){throw 'Unexpected launcher route'}
    }
    $search.Clear()
    if($list.Items.Count -ne $cards.Count){throw 'Reset did not restore list'}
    if($Snapshot){
        $bitmap=[Bitmap]::new($window.Width,$window.Height)
        try{
            $window.DrawToBitmap($bitmap,[Rectangle]::new(0,0,$bitmap.Width,$bitmap.Height))
            $bitmap.Save($Snapshot,[Imaging.ImageFormat]::Png)
        }finally{$bitmap.Dispose()}
    }
    "Verified $index local guide entries, layout, search and launch targets (preview=$canLaunch)"
}finally{$window.Dispose()}
