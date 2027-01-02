#requires -Version 7.4
# Prepare an opt-in local preview from reviewed local builds. No changes to the normal registry.
param([switch]$Launch,[switch]$Prebuilt,[string]$HostExe="$PSScriptRoot/../../Servant/target/release/haiyue-pet.exe")
$ErrorActionPreference='Stop'
$old=$env:LOCALAPPDATA
Push-Location -LiteralPath "$PSScriptRoot/.."
try {
    $work=Join-Path $old ("Servant-Preview/preview-"+[guid]::NewGuid().ToString('N').Substring(0,10))
    [void][IO.Directory]::CreateDirectory($work)
    $env:LOCALAPPDATA=[IO.Directory]::CreateDirectory((Join-Path $work 'profile')).FullName
    Copy-Item -LiteralPath $HostExe -Destination "$work/HaiyuePet.exe"
    $catalog=Get-Content -LiteralPath dist/catalog.json -Raw|ConvertFrom-Json
    foreach($id in 'tools','play'){
        $p=$catalog.plugins|Where-Object id -ceq $id
        if(!$p -or $p.file -cne "$id-$($p.version).zip" -or $p.version -notmatch '^\d+\.\d+\.\d+$'){throw "Invalid catalog entry $id"}
        $zip="$PWD/dist/$($p.file)"
        if((Get-FileHash -LiteralPath $zip).Hash -ne $p.sha256){throw "Digest mismatch $id"}
        [IO.Compression.ZipFile]::ExtractToDirectory($zip,$work)
    }
    $module="./packages/appearance-hya"
    $appearance=if($Prebuilt){
        Get-FileHash -LiteralPath 'dist/appearance/repository/index.json'|Select-Object Path,Hash
    }else{& "$module/pack.ps1"}
    $params=@{HostExe="$work/HaiyuePet.exe"; ProfileDir=$env:LOCALAPPDATA; Index=$appearance.Path; IndexSha256=$appearance.Hash}
    $status=& "$module/install.ps1" @params -Action Install -Kind Provider -Id servant.hya
    foreach($asset in 'haiyue.whale','haiyue.maple'){
        $status=& "$module/install.ps1" @params -Action Install -Kind Asset -Id $asset
    }
    if($status.assets.Count -ne 2 -or @($status.assets|Where-Object state -ne 'ready').Count){
        throw "Managed avatars unavailable"
    }
    "Installed $($status.providers[0].id) $($status.providers[0].version), two asset packs"
    $broker=Join-Path $work 'tools/dist/servant-tools.exe'
    $toolVersion=& $broker --version | Out-String
    $catalogVersion=($catalog.plugins|Where-Object id -ceq 'tools').version
    if($LASTEXITCODE -or $toolVersion.Trim() -cne $catalogVersion){throw 'Toolbox version mismatch'}
    $inventory=& $broker --tool-catalog | ConvertFrom-Json
    if($LASTEXITCODE -or $inventory.v -ne 1){throw 'Toolbox catalog unavailable'}
    $scoped=@{'office.review'='read';'office.extract'='create';'office.revise'='copy';'office.receivechart'='create';'office.guide'='create';'window.frame'='create'}
    foreach($operation in $scoped.Keys){
        $entry=@($inventory.tools|Where-Object id -ceq $operation)
        if($entry.Count -ne 1 -or !$entry[0].oneUseTicket -or $entry[0].effect -cne $scoped[$operation]){
            throw "Invalid tool authorization metadata for $operation"
        }
    }
    $bundle=@($inventory.tools|Where-Object id -ceq 'office.bundle')
    if($bundle.Count -ne 1 -or $bundle[0].effect -cne 'copy' -or $bundle[0].oneUseTicket -or
        $bundle[0].inputSchema.additionalProperties -or ($bundle[0].inputSchema.required -join ',') -cne 'ids' -or
        $bundle[0].inputSchema.properties.ids.minItems -ne 2 -or $bundle[0].inputSchema.properties.ids.maxItems -ne 8 -or
        !$bundle[0].inputSchema.properties.ids.uniqueItems){
        throw 'Invalid bundle permissions or bounds'
    }
    foreach($operation in 'office.recent','office.locate','office.handoff','office.revokehandoff'){
        $entry=@($inventory.tools|Where-Object id -ceq $operation)
        $required=if($operation -eq 'office.recent'){'format'}else{'id'}
        $effect=if($operation -eq 'office.handoff'){'grant'}elseif($operation -eq 'office.revokehandoff'){'revoke'}else{'read'}
        if($entry.Count -ne 1 -or $entry[0].oneUseTicket -or $entry[0].effect -cne $effect -or
            $entry[0].inputSchema.additionalProperties -or
            ($entry[0].inputSchema.required|Join-String -Separator ',') -cne $required){
            throw "Invalid recent output metadata for $operation"
        }
    }
    foreach($operation in 'office.columnchart','office.linechart'){
        $entry=@($inventory.tools|Where-Object id -ceq $operation)
        if($entry.Count -ne 1 -or $entry[0].oneUseTicket -or $entry[0].effect -cne 'create' -or
            $entry[0].inputSchema.additionalProperties -or
            ($entry[0].inputSchema.required|Sort-Object|Join-String -Separator ',') -cne 'body,title'){
            throw "Invalid chart creation metadata for $operation"
        }
    }
    foreach($operation in 'window.check','window.select','window.plan'){
        $entry=@($inventory.tools|Where-Object id -ceq $operation)
        if($entry.Count -ne 1 -or !$entry[0].oneUseTicket -or $entry[0].effect -cne 'interact' -or
            $entry[0].cancel -cne 'none' -or $entry[0].inputSchema.additionalProperties -or
            ($entry[0].inputSchema.required|Join-String -Separator ',') -cne 'ticket'){
            throw "Invalid window authorization metadata for $operation"
        }
    }
    "Verified tools $catalogVersion, $($inventory.tools.Count) operations, Office and window permissions"
    & "$work/tools/tools/register.ps1" Install
    $binding=Get-Content -LiteralPath "$env:LOCALAPPDATA/HaiyuePet/extensions/tools.reply" -Raw|ConvertFrom-Json
    if($binding.id -cne 'tools' -or $binding.api -ne 1 -or $binding.version -cne $catalogVersion -or
        $binding.sha256 -cne (Get-FileHash -LiteralPath $broker).Hash.ToLowerInvariant() -or
        ($binding.formats.id -join ',') -cne 'document,checklist'){
        throw 'Missing or outdated reply export binding'
    }
    'Verified DOCX and checklist reply writers'
    & "$work/play/tools/register.ps1" Install
    $gameCatalog=(Resolve-Path -LiteralPath 'dist/catalog.json').Path
    if($Prebuilt){
        # Make the selected adapters reinstallable after the kit is removed.
        $library=[IO.Directory]::CreateDirectory("$work/games").FullName
        $items=@($catalog.plugins|Where-Object kind -ceq 'game')
        if($items.Count -ne 3){throw 'Expected exactly three offline games'}
        foreach($game in $items){
            if($game.id -cnotin 'game.whale-maker','game.dafeiyu','game.tide-rescue' -or
               $game.version -cnotmatch '^\d+\.\d+\.\d+$' -or $game.file -cne "$($game.id)-$($game.version).zip"){
                throw 'Unexpected offline game'
            }
            $file=Join-Path $library $game.file
            Copy-Item -LiteralPath "dist/$($game.file)" -Destination $file
            if((Get-FileHash -LiteralPath $file).Hash -ne $game.sha256){throw 'Invalid offline game digest'}
        }
        $gameCatalog=Join-Path $library 'catalog.json'
        [IO.File]::WriteAllText($gameCatalog,(@{format=1;plugins=$items}|ConvertTo-Json -Depth 16))
    }
    & "$work/play/tools/adapters.ps1" Connect -Catalog $gameCatalog -Sha256 (Get-FileHash -LiteralPath $gameCatalog).Hash
    foreach($slug in 'whale-maker','dafeiyu','tide-rescue'){& "$work/play/tools/adapters.ps1" Install $slug}
    foreach ($title in '鲸屿制造','大肥鱼','潮汐救援') {
        $report=& "$work/HaiyuePet.exe" --extension-test play "学习报告 $title" 2>&1|Out-String
        if($LASTEXITCODE -or $report -notmatch 'active=false' -or !$report.Contains("$title · 学习报告") -or
            $report -notmatch '学习已关闭' -or $report -notmatch '暂无训练记录'){
            throw "Expected an empty, opt-in game profile for $title"
        }
        "Verified $title report, learning disabled"
    }
    $result=& "$work/HaiyuePet.exe" --extension-test tools '帮助' 2>&1|Out-String
    if($LASTEXITCODE -or $result -notmatch '表格' -or $result -notmatch '配对项目'){throw "Extension unavailable $result"}
    # Copy only the indexed, verified artifacts and two launcher scripts. Keep
    # the trusted digest separate from the archive directory. No Node at launch.
    if($status.gallery_api -ne 1){throw 'Host lacks the appearance gallery interface'}
    $dir=[IO.Directory]::CreateDirectory("$work/appearance/repository").FullName
    foreach($script in 'gallery.ps1','install.ps1'){
        Copy-Item -LiteralPath "$module/$script" -Destination "$work/appearance/$script"
    }
    Copy-Item -LiteralPath $appearance.Path -Destination "$dir/index.json"
    if((Get-FileHash -LiteralPath "$dir/index.json").Hash -ne $appearance.Hash){throw 'Catalog changed'}
    $local=Get-Content -LiteralPath "$dir/index.json" -Raw|ConvertFrom-Json
    foreach($part in @($local.provider)+@($local.assets)){
        if($part.file -cnotmatch '^(servant\.hya|haiyue\.(whale|maple))-\d+\.\d+\.\d+\.(json|zip)$'){
            throw 'Unexpected appearance artifact'
        }
        $source=Join-Path (Split-Path -Parent $appearance.Path) $part.file
        $dest=Join-Path $dir $part.file
        Copy-Item -LiteralPath $source -Destination $dest
        if((Get-FileHash -LiteralPath $dest).Hash -ne $part.sha256){throw 'Artifact changed'}
    }
    $launcher=(Get-Content -LiteralPath tools/run-preview.ps1 -Raw).Replace('__GALLERY_SHA256__',$appearance.Hash)
    foreach($file in 'guide.ps1','guide.json'){
        Copy-Item -LiteralPath "tools/$file" -Destination "$work/$file"
    }
    $files=@('guide.ps1','guide.json','HaiyuePet.exe','appearance/gallery.ps1','appearance/install.ps1',
        'appearance/repository/index.json','tools/dist/ServantOffice.exe','tools/dist/ServantText.exe',
        'tools/dist/ServantProjects.exe','tools/dist/ServantWindow.exe','tools/dist/servant-tools.exe',
        'play/dist/servant-play.exe','play/dist/capabilities/haiyue.partner/game-partner.exe')
    foreach($part in @($local.provider)+@($local.assets)){$files+='appearance/repository/'+$part.file}
    if($Prebuilt){
        $files+='games/catalog.json'
        foreach($game in $items){$files+='games/'+$game.file}
    }
    $pins=[ordered]@{}
    foreach($file in $files){$pins.Add($file,(Get-FileHash -LiteralPath "$work/$file").Hash)}
    $launcher=$launcher.Replace('__STATIC_HASHES__',($pins|ConvertTo-Json -Compress))
    [IO.File]::WriteAllText("$work/Start.ps1",$launcher)
    & "$work/Start.ps1" -VerifyOnly
    & "$work/guide.ps1" -Verify
    & ./tools/shortcuts.ps1 -Preview $work
    if(!(Test-Path -LiteralPath "$work/Guide.lnk" -PathType Leaf)){throw 'Missing usage guide shortcut'}
    foreach($app in 'Window','Office','Projects','Text'){
        if(!(Test-Path -LiteralPath "$work/$app.lnk" -PathType Leaf) -or !(Test-Path -LiteralPath "$work/tools/dist/Servant$app.exe" -PathType Leaf)){
            throw "Missing preview application $app"
        }
    }
    if(!(Test-Path -LiteralPath "$work/Gallery.lnk" -PathType Leaf)){throw 'Missing gallery shortcut'}
    if(!(Test-Path -LiteralPath "$work/Frames.lnk" -PathType Leaf)){throw 'Missing recording review shortcut'}
    "Verified offline gallery, native sampler and pinned appearance artifacts"
    "Preview $work/Start.ps1"
    if($Launch){& "$work/Start.ps1"}
}finally{
    $env:LOCALAPPDATA=$old
    Pop-Location
}
