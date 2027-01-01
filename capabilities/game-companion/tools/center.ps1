#requires -Version 7.4
param([string]$Smoke,[switch]$Exercise)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework,PresentationCore,WindowsBase
$mgr="$PSScriptRoot/adapters.ps1"
$setup="$PSScriptRoot/setup.ps1"
[xml]$layout=@'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Title="Servant · 插件中心"
 Width="1036" Height="704" MinWidth="940" MinHeight="608" WindowStartupLocation="CenterScreen"
 Background="#F3F6FA" Foreground="#172D44" FontFamily="Microsoft YaHei UI" FontSize="14" UseLayoutRounding="True">
 <Window.Resources>
  <Style TargetType="Button">
   <Setter Property="BorderThickness" Value="0"/><Setter Property="Padding" Value="17,10"/>
   <Setter Property="Margin" Value="0,0,8,0"/><Setter Property="Background" Value="#E7EFF8"/>
   <Setter Property="Foreground" Value="#1E4B79"/><Setter Property="Cursor" Value="Hand"/>
   <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Button">
    <Border Name="Shape" CornerRadius="7" Background="{TemplateBinding Background}" Padding="{TemplateBinding Padding}">
      <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
    </Border>
    <ControlTemplate.Triggers><Trigger Property="IsMouseOver" Value="True"><Setter TargetName="Shape" Property="Opacity" Value="0.79"/></Trigger>
    <Trigger Property="IsEnabled" Value="False"><Setter TargetName="Shape" Property="Opacity" Value="0.46"/></Trigger></ControlTemplate.Triggers>
   </ControlTemplate></Setter.Value></Setter>
  </Style>
  <Style TargetType="ListBoxItem"><Setter Property="Padding" Value="0"/><Setter Property="Margin" Value="0,1"/>
   <Setter Property="HorizontalContentAlignment" Value="Stretch"/>
   <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ListBoxItem">
    <Border Name="Card" CornerRadius="8" Background="Transparent" Padding="14,10"><ContentPresenter/></Border>
    <ControlTemplate.Triggers>
      <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="Card" Property="Background" Value="#F1F6FC"/></Trigger>
      <Trigger Property="IsSelected" Value="True"><Setter TargetName="Card" Property="Background" Value="#DFECFF"/></Trigger>
    </ControlTemplate.Triggers>
   </ControlTemplate></Setter.Value></Setter>
  </Style>
 </Window.Resources>
 <Border Background="#F3F6FA" Padding="28,22,28,18"><Grid>
  <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="24"/><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
  <DockPanel>
    <StackPanel DockPanel.Dock="Right" Orientation="Horizontal" VerticalAlignment="Center">
     <CheckBox Name="Auto" VerticalAlignment="Center" Margin="0,0,22,0" Content="自动更新游戏" ToolTip="每 6 小时检查一次已安装的签名游戏。手动回退会暂停该游戏自动升级。"/>
     <Button Name="Update" Content="检查更新" ToolTip="自动更新已启用时，立即升级可自动更新的游戏"/>
     <Button Name="Online" Content="同步签名目录" Background="#215AC6" Foreground="White" Margin="0"/>
    </StackPanel>
    <StackPanel><TextBlock Text="SERVANT    /    插件中心" FontSize="23" FontWeight="Bold"/>
     <TextBlock Name="Source" Foreground="#53708B" Margin="1,6,0,0"/></StackPanel>
  </DockPanel>
  <Grid Grid.Row="2">
   <Grid.ColumnDefinitions><ColumnDefinition Width="1.35*"/><ColumnDefinition Width="18"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
   <Border Background="White" CornerRadius="14" Padding="16">
    <DockPanel>
     <Grid DockPanel.Dock="Top" Margin="0,0,0,14">
      <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition Width="12"/><ColumnDefinition Width="126"/></Grid.ColumnDefinitions>
      <Border Background="#F3F6FA" CornerRadius="7" Padding="12,10">
       <Grid><TextBox Name="Query" Background="Transparent" BorderThickness="0" VerticalContentAlignment="Center"/>
        <TextBlock Name="Hint" Text="搜索名称或插件 ID" Foreground="#72859A" IsHitTestVisible="False"/></Grid>
      </Border>
      <ComboBox Grid.Column="2" Name="Filter" SelectedIndex="0" VerticalContentAlignment="Center" Padding="8">
       <ComboBoxItem>全部插件</ComboBoxItem><ComboBoxItem>已安装</ComboBoxItem><ComboBoxItem>可升级</ComboBoxItem>
       <ComboBoxItem>直接陪玩</ComboBoxItem><ComboBoxItem>开发套件</ComboBoxItem><ComboBoxItem>角色形象</ComboBoxItem>
      </ComboBox>
     </Grid>
     <TextBlock DockPanel.Dock="Bottom" Name="Count" Margin="8,10,0,0" Foreground="#64798D" FontSize="12"/>
     <ListBox Name="List" BorderThickness="0" ScrollViewer.HorizontalScrollBarVisibility="Disabled">
      <ListBox.ItemTemplate><DataTemplate>
       <DockPanel><TextBlock DockPanel.Dock="Right" Text="{Binding State}" VerticalAlignment="Center" Foreground="{Binding Color}" FontSize="13" Margin="10,0,8,0"/>
        <Border Width="42" Height="42" Background="{Binding Tint}" CornerRadius="11" Margin="0,0,14,0">
         <TextBlock Text="{Binding Icon}" FontSize="21" FontFamily="Segoe MDL2 Assets" Foreground="{Binding Ink}" VerticalAlignment="Center" HorizontalAlignment="Center"/>
        </Border>
        <StackPanel><TextBlock Text="{Binding Title}" TextTrimming="CharacterEllipsis" FontWeight="SemiBold" FontSize="15"/>
        <TextBlock Text="{Binding Summary}" TextTrimming="CharacterEllipsis" FontSize="12" Foreground="#64798D" Margin="0,3,0,0"/></StackPanel>
       </DockPanel>
      </DataTemplate></ListBox.ItemTemplate>
     </ListBox>
    </DockPanel>
   </Border>
   <Border Grid.Column="2" Background="White" CornerRadius="14" Padding="24">
    <ScrollViewer VerticalScrollBarVisibility="Auto">
     <StackPanel>
      <TextBlock Name="Kind" Foreground="#215AC6" FontWeight="SemiBold"/>
      <TextBlock Name="Title" FontWeight="Bold" FontSize="23" Margin="0,9,0,4" TextWrapping="Wrap"/>
      <TextBlock Name="Identity" Foreground="#657C93" FontFamily="Consolas" TextWrapping="Wrap"/>
      <Border Margin="0,20,0,16" CornerRadius="10" Padding="16" Background="#F3F6FA">
       <StackPanel><TextBlock Name="Versions" LineHeight="25" TextWrapping="Wrap"/>
        <TextBlock Name="Trust" Margin="0,10,0,0" Foreground="#147C66" TextWrapping="Wrap"/></StackPanel>
      </Border>
      <TextBlock Name="Description" TextWrapping="Wrap" Foreground="#496077" LineHeight="24"/>
      <WrapPanel Margin="0,22,0,0"><Button Name="Install" Content="安装" Background="#215AC6" Foreground="White"/>
       <Button Name="Rollback" Content="回退"/><Button Name="Uninstall" Content="卸载" Background="#FBEDEE" Foreground="#B23A49"/></WrapPanel>
      <TextBlock Name="Digest" TextWrapping="Wrap" Foreground="#6F849A" FontFamily="Consolas" FontSize="12" Margin="0,24,0,0"/>
     </StackPanel>
    </ScrollViewer>
   </Border>
  </Grid>
  <StackPanel Grid.Row="3" Margin="0,12,0,0"><ProgressBar Name="Busy" Height="3" Visibility="Hidden" IsIndeterminate="True"/>
   <TextBlock Name="Notice" Margin="0,9,0,0" Foreground="#405E79" TextWrapping="Wrap" MaxHeight="48" Text="选择左侧插件查看详情。"/></StackPanel>
 </Grid></Border>
</Window>
'@
$win=[Windows.Markup.XamlReader]::Load([Xml.XmlNodeReader]::new($layout))
$ui=@{}
foreach ($node in $layout.SelectNodes('//*[@Name]')) {$ui[$node.Name]=$win.FindName($node.Name)}
$state=@{rows=@();current=$null;job=$null}
$types=@{arcade='直接陪玩';driver='独立原生驱动';kit='开发套件';provider='原生提供方';hya='角色形象';native='陪玩扩展'}
$names=@{'haiyue.whale'='小鲸';'haiyue.maple'='小枫';'haiyue.swordsman'='凛';play='游戏陪玩'}
function Select-Detail {
    $item=$ui.List.SelectedItem
    $state.current=$item
    foreach ($b in 'Install','Rollback','Uninstall') {$ui[$b].IsEnabled=$false}
    if (!$item) {
        $ui.Title.Text='暂无匹配的插件'
        foreach ($name in 'Identity','Description','Kind','Versions','Trust','Digest') {$ui[$name].Text=''}
        return
    }
    $p=$item.Plugin
    $ui.Kind.Text=$types[$p.runtime]
    $ui.Title.Text=$item.Title
    $ui.Identity.Text=$p.id
    $ui.Versions.Text="发行版本    $($p.version)   ·   $($item.Size)"+[Environment]::NewLine+"本地版本    $($item.Local)"
    $ui.Trust.Text=if ($item.Hold) {'已回退，暂停自动升级'} elseif ($state.tag) {'已验证发行签名'} else {'本地目录 · 手动信任'}
    $ui.Digest.Text="SHA-256   "+$p.sha256
    $ui.Description.Text=switch ($p.runtime) {
        'driver' {"独立游戏与训练逻辑在 AppContainer 沙箱中运行。输入 /play 陪我玩$($item.Title) 开局，或 /play 训练游戏 $($item.Title) 对照训练。"}
        'arcade' {"安装后输入 /play 陪我玩$($item.Title) 即可开局。升级会保留上一版，卸载保留学习记录。"}
        'kit' {'下载开发模板。请在陪玩菜单生成并审查策略候选。卸载模板不会移除已批准的候选。'}
        'provider' {'下载后，在陪玩菜单的本机安装入口审查权限并批准。'}
        'hya' {'选择 HaiyuePet.exe 所在位置添加形象，再到宿主的形象菜单预览和启用。已有同名文件夹会得到保留。'}
        'native' {'原生扩展以当前用户身份运行。升级后重新打开陪玩。可回退到之前注册的扩展。'}
    }
    $ui.Install.Content=if ($item.CanUpgrade) {'升级'} elseif ($p.kind -eq 'avatar') {'添加形象'} else {'安装'}
    $ui.Install.IsEnabled=(!$item.Present -or $item.CanUpgrade) -and ($p.kind -eq 'game' -or $state.tag)
    $ui.Rollback.IsEnabled=$item.CanRollback
    $ui.Uninstall.IsEnabled=$item.Present -and $p.kind -eq 'game'
}
function Filter-Items {
    $q=$ui.Query.Text.Trim()
    $ui.Hint.Visibility=if($q){'Hidden'}else{'Visible'}
    $items=@($state.rows|Where-Object {
        (!$q -or ($_.Title+' '+$_.Plugin.id).Contains($q,[StringComparison]::OrdinalIgnoreCase)) -and
        $(switch ($ui.Filter.SelectedIndex) {
            1 {$_.Present} 2 {$_.CanUpgrade} 3 {$_.Plugin.runtime -in 'arcade','driver'}
            4 {$_.Plugin.runtime -eq 'kit'} 5 {$_.Plugin.kind -eq 'avatar'} default {$true}
        })
    })
    $prior=$state.current.Plugin.id
    $ui.List.ItemsSource=$items
    $ui.Count.Text="$($items.Count) 个插件   /   已安装 $(@($state.rows|Where-Object Present).Count) 个"
    $item=$items|Where-Object {$_.Plugin.id -eq $prior}|Select-Object -First 1
    if ($item) {$ui.List.SelectedItem=$item} elseif ($items.Count) {$ui.List.SelectedIndex=0}
    Select-Detail
}
function Reload-Center {
    $snapshot=& $mgr Status|ConvertFrom-Json -AsHashtable
    $state.tag=$snapshot.tag
    if ($snapshot.warning) {$ui.Notice.Text=$snapshot.warning}
    $ui.Source.Text=if ($state.tag) {"HaiyueStudio   /   $($state.tag)   ·   已验签"} else {'本地目录  ·  同步签名目录以浏览在线插件'}
    $ui.Auto.IsChecked=[bool]$snapshot.auto
    $ui.Auto.IsEnabled=[bool]$state.tag
    $all=@($snapshot.plugins)
    foreach ($slug in $snapshot.installed.Keys) {
        if ("game.$slug" -notin $all.id) {
            $r=$snapshot.installed[$slug].active
            $all+=@{kind='game';id="game.$slug";version=$r.version;runtime=$r.runtime;sha256=$r.sha256;title=$r.title}
        }
    }
    $reg="$env:LOCALAPPDATA/HaiyuePet/extensions/play.json"
    $state.rows=@(foreach ($p in $all) {
        $isGame=$p.kind -eq 'game'
        $slot=if ($isGame) {$snapshot.installed[$p.id.Substring(5)]}
        $local=$slot.active.version
        $prev=[bool]$slot.previous
        if ($p.id -eq 'play' -and (Test-Path $reg)) {
            $local=(Get-Content $reg -Raw|ConvertFrom-Json).version
            $prev=Test-Path "$env:LOCALAPPDATA/Servant-Plugins/previous.json"
        }
        $size=if ($p.bytes) {'{0:N1} MiB' -f ($p.bytes/1MB)}else{'离线'}
        $update=$local -and [version]$local -lt [version]$p.version
        $icon,$tint,$ink=switch ($p.runtime) {
            'hya' {0xE77B,'#FCE8EE','#B63A69'}
            'kit' {0xE950,'#EDE7FF','#7653C2'}
            'native' {0xE74C,'#D8F2EE','#107765'}
            default {0xE7FC,'#E2EEFF','#225BD1'}
        }
        [pscustomobject]@{Title=if ($p.title) {$p.title}else{$names[$p.id]};Plugin=$p
            State=if ($update) {'有更新'}elseif ($local){'已安装'}else{$size}
            Size=$size;Icon=[string][char]$icon;Tint=$tint;Ink=$ink;Hold=$slot.hold
            Color=if ($update){'#C26320'}elseif ($local){'#13745A'}else{'#5F7893'}
            Local=if ($local){$local}elseif ($p.kind -eq 'avatar'){'由宿主管理'}else{'未安装'}
            Present=[bool]$local;CanUpgrade=$update;CanRollback=$prev
            Summary="$($types[$p.runtime])   ·   v$($p.version)"}
    })
    Filter-Items
}
$timer=[Windows.Threading.DispatcherTimer]::new()
$timer.Interval=[timespan]::FromMilliseconds(150)
function Invoke-Center([string]$operation) {
    if ($state.job) {return}
    $p=$state.current.Plugin
    $file=$mgr
    $params=@{Action=$operation}
    if ($operation -in 'Install','Upgrade','Uninstall','Rollback') {
        if ($p.kind -eq 'game') {$params.Game=$p.id.Substring(5)}
        else {
            $file=$setup
            $params=@{Id=$p.id;Cached=$true;Rollback=($operation -eq 'Rollback')}
            if ($p.kind -eq 'avatar') {
                $dialog=[Microsoft.Win32.OpenFileDialog]::new()
                $dialog.Filter='Servant|HaiyuePet.exe'
                if (!$dialog.ShowDialog()) {return}
                $params.HostExe=$dialog.FileName
            }
        }
    }
    $ui.Notice.Text='正在处理，请稍候…'
    $ui.Busy.Visibility='Visible'
    $win.Content.IsEnabled=$false
    $state.job=[PowerShell]::Create()
    [void]$state.job.AddCommand($file).AddParameters($params)
    $state.pending=$state.job.BeginInvoke()
    $timer.Start()
}
$timer.Add_Tick({
    if (!$state.pending.IsCompleted) {return}
    $timer.Stop()
    try {
        $msg=($state.job.EndInvoke($state.pending)|Out-String).Trim()
        if ($state.job.HadErrors) {throw $state.job.Streams.Error[0]}
        $ui.Notice.Text=if($msg){$msg.Replace([Environment]::NewLine,'  ·  ')}else{'检查完成'}
    } catch {$ui.Notice.Text=$_.Exception.GetBaseException().Message}
    finally {
        $state.job.Dispose()
        $state.job=$null
        $win.Content.IsEnabled=$true
        $ui.Busy.Visibility='Hidden'
        try {Reload-Center} catch {$ui.Notice.Text=$_.Exception.Message}
        if ($Exercise -and $Smoke) {
            $state.result=$ui.Notice.Text
            $win.Close()
        }
    }
})
$ui.Query.Add_TextChanged({Filter-Items})
$ui.Filter.Add_SelectionChanged({Filter-Items})
$ui.List.Add_SelectionChanged({Select-Detail})
$ui.Auto.Add_Click({if ($ui.Auto.IsChecked) {Invoke-Center EnableAuto}else{Invoke-Center DisableAuto}})
$ui.Online.Add_Click({Invoke-Center Online})
$ui.Update.Add_Click({if ($ui.Auto.IsChecked) {Invoke-Center Auto}else{Invoke-Center Online}})
$ui.Install.Add_Click({if($state.current.CanUpgrade){Invoke-Center Upgrade}else{Invoke-Center Install}})
$ui.Rollback.Add_Click({Invoke-Center Rollback})
$ui.Uninstall.Add_Click({Invoke-Center Uninstall})
$win.Add_Closing({param($sender,$e) if ($state.job) {$e.Cancel=$true}})
$win.Add_ContentRendered({
    try {Reload-Center} catch {$ui.Notice.Text=$_.Exception.Message}
    if ($Smoke) {
        $ui.Query.Text='pong'
        if ($ui.List.Items.Count -ne 1 -or $ui.Identity.Text -ne 'game.pong') {throw "插件中心检索失败 $($ui.Notice.Text)"}
        $ui.Query.Text=''
        $ui.List.ScrollIntoView($ui.List.SelectedItem)
        $win.UpdateLayout()
        $bmp=[Windows.Media.Imaging.RenderTargetBitmap]::new([int]$win.Content.ActualWidth,[int]$win.Content.ActualHeight,96,96,[Windows.Media.PixelFormats]::Pbgra32)
        $bmp.Render($win.Content)
        $encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new()
        $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
        $stream=[IO.File]::Create($Smoke)
        try {$encoder.Save($stream)} finally {$stream.Dispose()}
        if ($Exercise) {
            if (!([IO.Path]::GetFullPath($env:LOCALAPPDATA)).StartsWith([IO.Path]::GetTempPath()) -or $state.current.Present) {throw 'Only use with an empty test profile'}
            $ui.Install.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
        } else {$win.Close()}
    }
})
[void]$win.ShowDialog()
if ($Exercise -and $Smoke) {
    if ($state.result -notmatch 'Install pong .* OK') {throw "安装按钮测试失败 $($state.result)"}
    "PASS center $($state.result)"
}
