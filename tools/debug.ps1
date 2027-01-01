#requires -Version 7.4
param([ValidateSet('whale-maker','dafeiyu')][string]$Id='whale-maker',[string]$Smoke)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework,PresentationCore,WindowsBase
$root=Split-Path $PSScriptRoot
$record=Get-Content "$root/evidence/debug/$Id.json" -Raw|ConvertFrom-Json
$game=Get-Content "$root/games/$Id/origin.json" -Raw|ConvertFrom-Json
if($record.digest -ne $game.digest){throw '源码已更新，请重新采集轨迹'}
$grid=$Id -eq 'dafeiyu'
$win=[Windows.Markup.XamlReader]::Parse([IO.File]::ReadAllText("$PSScriptRoot/debug.xaml"))
foreach($name in 'Board','Rooms','Heading','Summary','CursorBar','Back','Run','Next','Overlay','Stamp'){
    Set-Variable -Name $name -Value $win.FindName($name)
}
$Heading.Text=$game.title+'   /   轨迹调试'
foreach($q in $record.data){
    [void]$Rooms.Items.Add($(if($grid){"关卡 $($q.level)    "+$game.rooms[$q.level-1].key}else{"赛道种子    $($q.seed)"}))
}
$timer=[Windows.Threading.DispatcherTimer]::new()
$timer.Interval=[timespan]::FromMilliseconds($(if($grid){380}else{45}))
function Draw-Block($x,$y,$w,$h,$color,$label='',$radius=4){
    $e=[Windows.Controls.Border]::new()
    $e.Background=$color;$e.CornerRadius=$radius;$e.Width=$w;$e.Height=$h
    if($label){
        $l=[Windows.Controls.TextBlock]::new();$l.Text=$label;$l.FontWeight='Bold';$l.Foreground='#12304A'
        $l.HorizontalAlignment='Center';$l.VerticalAlignment='Center';$e.Child=$l
    }
    [Windows.Controls.Canvas]::SetLeft($e,$x);[Windows.Controls.Canvas]::SetTop($e,$y)
    [void]$Board.Children.Add($e)
}
function Draw-Label($x,$y,$label,$color='#C6E2ED'){
    $e=[Windows.Controls.TextBlock]::new();$e.Text=$label;$e.Foreground=$color
    [Windows.Controls.Canvas]::SetLeft($e,$x);[Windows.Controls.Canvas]::SetTop($e,$y)
    [void]$Board.Children.Add($e)
}
function Show-Frame{
    $q=$record.data[$Rooms.SelectedIndex]
    $i=[int]$CursorBar.Value
    $frame=$q.frames[$i]
    $Board.Children.Clear()
    $Stamp.Text="FRAME   $i / $($q.frames.Count-1)"
    if($grid){
        for($y=1;$y -lt $q.size[1]-1;$y++){
            for($x=1;$x -lt $q.size[0]-1;$x++){Draw-Block (4+$x*38) (-19+$y*38) 36 36 '#1D4057'}
        }
        $labels="鱼旗石墙火冰是我胜推阻热融险"
        $used=@{}
        foreach($u in $frame){
            $pos=$u[1];$k=$u[0]
            $color=if($k -ge 16){'#ABD9FF'}elseif($k -eq 0){'#65E6C7'}else{'#F7CB7B'}
            $x=7+($pos%16)*38;$y=-16+[math]::Floor($pos/16)*38
            if($used[$pos]){Draw-Block ($x+13) ($y+13) 21 21 $color $labels[$k%16]}
            else{Draw-Block $x $y 30 30 $color $labels[$k%16]}
            $used[$pos]=1
        }
        if($Overlay.IsChecked){
            foreach($n in 0..$i){
                foreach($u in $q.frames[$n]){
                    if($u[0] -eq 0){$p=$u[1];Draw-Block (19+($p%16)*38) (9+[math]::Floor($p/16)*38) 6 6 '#FF805E'}
                }
            }
        }
        Draw-Label 547 42 '规则字块   /   浅蓝色' '#ABD9FF'
        Draw-Label 547 83 '移动序列'
        Draw-Label 547 116 $q.actions '#75EFCD'
        Draw-Label 547 183 "发现状态    $($q.seen)"
        Draw-Label 547 220 "搜索展开    $($q.before)   →   $($q.expanded)"
        $action=if($i -eq 0){'初始局面'}else{'右左上下'['RLUD'.IndexOf($q.actions[$i-1])]}
        $Summary.Text="第 $i 步    ·    $action    /    剩余 $($q.actions.Length-$i) 步"
    }else{
        Draw-Label 28 24 "P2   /   起跳时长    $($q.holds -join '   ·   ')   帧" '#75EFCD'
        Draw-Label 603 24 "发现状态    $($q.seen)"
        Draw-Block 24 251 800 34 '#80D0C5'
        foreach($gap in $q.gaps){
            $x=24+$gap[0]*16
            Draw-Block $x 251 ($gap[1]*16) 38 '#122D42' '' 0
            if($Overlay.IsChecked){
                Draw-Block ($x-10) 99 2 152 '#BD8950'
                Draw-Label $x 289 "$($gap[1]) 格" '#FFCB83'
            }
        }
        if($Overlay.IsChecked){
            for($n=0;$n -lt $q.frames.Count;$n+=2){
                $v=$q.frames[$n];$c=if($n -le $i){'#77F3D3'}else{'#568098'}
                Draw-Block (22+16*$v[1]) (239-32*$v[2]) 5 5 $c
            }
        }
        Draw-Block (13+16*$frame[1]) (228-32*$frame[2]) 24 23 '#FFCF80' 'P2'
        $Summary.Text=('第 {0} 帧    /    横向 {1:N2} 格    ·    高度 {2:N2} 格    ·    跳跃 {3} 次' -f $frame)
    }
}
function Stop-Playback{$timer.Stop();$Run.Content='播放'}
$Rooms.Add_SelectionChanged({Stop-Playback;$CursorBar.Value=0;$CursorBar.Maximum=$record.data[$Rooms.SelectedIndex].frames.Count-1;Show-Frame})
$CursorBar.Add_ValueChanged({Show-Frame})
$Overlay.Add_Click({Show-Frame})
$Back.Add_Click({Stop-Playback;$CursorBar.Value--})
$Next.Add_Click({Stop-Playback;$CursorBar.Value++})
$timer.Add_Tick({if($CursorBar.Value -ge $CursorBar.Maximum){Stop-Playback}else{$CursorBar.Value++}})
$Run.Add_Click({
    if($timer.IsEnabled){Stop-Playback;return}
    if($CursorBar.Value -ge $CursorBar.Maximum){$CursorBar.Value=0}
    $Run.Content='暂停';$timer.Start()
})
$win.Add_Closed({Stop-Playback})
$Rooms.SelectedIndex=0
if(!$Smoke){[void]$win.ShowDialog();return}
$win.Show()
$Rooms.SelectedIndex=1
$CursorBar.Value=[math]::Floor($CursorBar.Maximum*.52)
$Next.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
$win.UpdateLayout()
$bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(905,590,96,96,[Windows.Media.PixelFormats]::Pbgra32)
$bitmap.Render($win.Content)
$encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new()
$encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
$stream=[IO.File]::Create($Smoke)
try{$encoder.Save($stream)}finally{$stream.Dispose();$win.Close()}
"PASS $Id $($Stamp.Text)"
