#requires -Version 7.4
# Render all bundled clips in the copied gallery using an isolated local preview.
param([Parameter(Mandatory)][string]$Preview)
$ErrorActionPreference='Stop'
$folder=(Resolve-Path -LiteralPath $Preview).Path
if((Split-Path -Leaf $folder) -cnotmatch '^preview-[0-9a-f]{10}$' -or
   (Split-Path -Parent $folder) -ne (Join-Path $env:LOCALAPPDATA 'Servant-Preview')){throw 'Select a fresh Servant preview'}
$shortcut=(New-Object -ComObject WScript.Shell).CreateShortcut("$folder/Gallery.lnk")
if(!$shortcut.Arguments.EndsWith(' -App Gallery') -or $shortcut.WorkingDirectory -ne $folder){throw 'Wrong gallery shortcut'}
$launcher=Get-Content -Raw -LiteralPath "$folder/Start.ps1"
if($launcher -cnotmatch "IndexSha256='([A-Fa-f0-9]{64})'"){throw 'No pinned gallery'}
$pin=$Matches[1]
foreach($file in 'gallery.ps1','install.ps1'){
    if((Get-FileHash -LiteralPath "$PSScriptRoot/$file").Hash -ne (Get-FileHash -LiteralPath "$folder/appearance/$file").Hash){
        throw "Unverified script $file"
    }
}
$hostFile="$folder/HaiyuePet.exe"
if((Get-FileHash $hostFile).Hash -ne (Get-FileHash "$PSScriptRoot/../../../Servant/target/release/haiyue-pet.exe").Hash){throw 'Wrong host'}
. "$folder/appearance/gallery.ps1"
$settings=@{ProfileDir="$folder/profile";HostExe=$hostFile;Index="$folder/appearance/repository/index.json";IndexSha256=$pin}
$observed=[Collections.Generic.HashSet[string]]::new()
$counts=@{Samples=0;Changing=0;Clips=0;First=$true}
$prior=& "$folder/appearance/install.ps1" @settings -Action Status
if($prior.current){throw 'Select an unused preview profile'}
Show-AppearanceGallery @settings -Probe {
    param($win,$state)
    $which=$win.Controls['child'].Controls['actor']
    $combo=$win.Controls['stage'].Controls['motion']
    if(!$state.Reel -or !$state.Atlas -or $state.PreviewMode -ne 'Preview'){throw 'Missing installed clip'}
    if($state.Frame -lt 1){return}
    $reel=$state.Reel
    $entry=$reel.id+'/'+$reel.action
    if(!$observed.Add($entry) -or $reel.fallback.Count -ne 0 -or $combo.Items.Count -ne 21){throw "Unexpected clip $entry"}
    $poses=[Collections.Generic.HashSet[string]]::new()
    foreach($pose in $reel.frames){
        if($pose.uv.Count -ne 4 -or $pose.place.Count -ne 4){throw 'Missing atlas or placement coordinates'}
        $null=$poses.Add(($pose.uv -join ',')+($pose.place -join ','))
    }
    if($poses.Count -gt 1){$counts.Changing++}
    $counts.Samples+=$reel.frames.Count
    $counts.Clips++
    if($counts.First){
        $counts.First=$false
        $slider=$win.Controls['stage'].Controls['time']
        $slider.Value=[Math]::Floor($slider.Maximum/2)
        $scroll=$slider.GetType().GetMethod('OnScroll',[Reflection.BindingFlags]'Instance,NonPublic')
        $null=$scroll.Invoke($slider,@([EventArgs]::Empty))
        if($state.Clock.IsRunning -or $state.Frame -ne $slider.Value){throw 'Scrub did not pause at selected sample'}
    }
    if($which.SelectedIndex -eq 0){
        if($combo.SelectedIndex -lt 20){$combo.SelectedIndex++}
        else{$which.SelectedIndex=1}
    }elseif($combo.SelectedIndex -gt 0){$combo.SelectedIndex--}
    else{$win.Close()}
}
$after=& "$folder/appearance/install.ps1" @settings -Action Status
if($counts.Clips -ne 42 -or $after.revision -cne $prior.revision){throw 'Expected 42 clips in unchanged registry'}
"PASS offline gallery, scrub and $($counts.Clips) native HYA clips, $($counts.Samples) sampled poses, $($counts.Changing) with changing poses"
