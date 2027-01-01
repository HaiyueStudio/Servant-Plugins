#requires -Version 7.4
[CmdletBinding()]
param(
 [Parameter(Mandatory,Position=0)][ValidateSet('Connect','Available','List','Install','Upgrade','Rollback','Uninstall','Verify','Online','Auto','EnableAuto','DisableAuto','Status')][string]$Action,
 [Parameter(Position=1)][ValidatePattern('^[a-z0-9-]{1,59}$')][string]$Game,
 [string]$Catalog,[string]$Sha256,[string]$Tag,[switch]$Scheduled
)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$root=Join-Path $env:LOCALAPPDATA 'HaiyuePet/adapters'
$releases=Join-Path $root 'releases'
$source=Join-Path $root 'source.json'
. "$PSScriptRoot/online.ps1"
$floorFile=Join-Path $root 'release.json'
$autoFile=Join-Path $root 'automatic.json'
$index=Join-Path $root 'state.json'
function Assert-Plain($path) {
    if ((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Unexpected link'}
}
function Write-Atomic($path,$data) {
    $tmp=Join-Path $root ([guid]::NewGuid().ToString('N')+'.tmp')
    try {
        [IO.File]::WriteAllText($tmp,($data|ConvertTo-Json -Depth 15 -Compress))
        [IO.File]::Move($tmp,$path,$true)
    } finally { [IO.File]::Delete($tmp) }
}
function Read-Record($path) {
    Assert-Plain $path
    if ((Get-Item -LiteralPath $path).Length -gt 2MB) {throw 'Oversized record'}
    Get-Content -LiteralPath $path -Raw -Encoding utf8|ConvertFrom-Json -AsHashtable -Depth 16
}
function Copy-Limited($reader,$writer,[long]$limit) {
    $buffer=[byte[]]::new(65536)
    while (($n=$reader.Read($buffer,0,$buffer.Length)) -gt 0) {
        $limit-=$n
        if ($limit -lt 0) {throw 'Download exceeds size limit'}
        $writer.Write($buffer,0,$n)
    }
}
function Receive-File([string]$location,[string]$path,[long]$max,[string]$hash) {
    if ($hash -notmatch '^[0-9a-f]{64}$') {throw 'A trusted SHA256 is required'}
    $client=$reply=$reader=$writer=$null
    try {
        if ($location -match '^https?://') {
            $uri=[uri]$location
            if (($uri.Scheme -ne 'https' -and !$uri.IsLoopback) -or $uri.UserInfo -or $uri.Query -or $uri.Fragment) {throw 'Only HTTPS or loopback HTTP is allowed'}
            $handler=[Net.Http.HttpClientHandler]::new()
            $handler.AllowAutoRedirect=$false
            $handler.UseCookies=$false
            $client=[Net.Http.HttpClient]::new($handler)
            $client.Timeout=[timespan]::FromSeconds(60)
            $reply=$client.GetAsync($uri,[Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
            if ([int]$reply.StatusCode -ne 200 -or $reply.Content.Headers.ContentLength -gt $max) {throw 'Unexpected HTTP response'}
            $reader=$reply.Content.ReadAsStream()
            if ($reader.CanTimeout) {$reader.ReadTimeout=30000}
        } else {
            if ($location -cnotmatch '^[a-zA-Z]:[\\/]') {throw 'Expected local absolute file or HTTPS URL'}
            Assert-Plain $location
            $reader=[IO.File]::OpenRead($location)
        }
        $writer=[IO.File]::Open($path,'CreateNew','Write','None')
        Copy-Limited $reader $writer $max
    } finally {
        foreach ($i in $writer,$reader,$reply,$client) {if ($null -ne $i) {$i.Dispose()}}
    }
    if ((Get-FileHash -LiteralPath $path).Hash -ne $hash) {throw 'SHA256 mismatch'}
}
function Assert-Descriptor($p) {
    if ($p.api -ne 1 -or $p.kind -cne 'game' -or $p.id -cnotmatch '^game\.[a-z0-9-]{1,59}$' -or
        $p.version -cnotmatch '^(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})$' -or
        $p.name -cne ('@servant/game-'+$p.id.Substring(5)) -or !$p.title -or $p.title -match '[\x00-\x1f]' -or $p.title.Length -gt 80) {throw 'Invalid game descriptor'}
    if ($p.runtime -eq 'driver') {
        if ($p.contract -cne 'game.session/v1' -or $p.requires.Count -ne 1 -or $p.requires[0] -cne 'play/adapters-v2' -or
            $p.entry -cne 'provider/plugin.json' -or $p.driver -cne ('adapter.'+$p.id.Substring(5))) {throw 'Invalid independent driver'}
        return
    }
    $contract=if ($p.runtime -eq 'kit') {'game.kit/v1'} else {'game.session/v1'}
    if ($p.contract -cne $contract -or $p.requires.Count -ne 1 -or $p.requires[0] -cne 'play/adapters-v1') {throw 'Unsupported adapter contract'}
    $entry=if ($p.id -ceq 'game.tank-battle') {'index.html'} else {$p.id.Substring(5)+'/index.html'}
    if (!(($p.runtime -ceq 'arcade' -and $p.driver -cmatch '^[a-z0-9-]+-v[0-9]+$' -and $p.entry -ceq $entry) -or
          ($p.runtime -ceq 'kit' -and $p.driver -cmatch '^local\.[a-z0-9-]+$' -and $p.entry -ceq 'kit.json') -or
          ($p.runtime -ceq 'provider' -and $p.driver -ceq 'orbital.relay' -and $p.entry -ceq 'provider/plugin.json'))) {throw 'Unsupported driver'}
}
function Assert-Path([string]$path) {
    if ($path.Length -gt 180 -or $path -eq 'manifest.json') {throw 'Invalid resource'}
    foreach ($seg in $path.Split('/')) {
        if ($seg -cnotmatch '^[a-zA-Z0-9_-][a-zA-Z0-9_.-]*$' -or $seg.EndsWith('.') -or
            $seg -match '^(con|nul|prn|com\d|lpt\d|aux)(\.|$)') {throw 'Unsafe path'}
    }
}
function Get-ReleaseDir($r) {
    if ($r.sha256 -cnotmatch '^[a-f0-9]{64}$') {throw 'Invalid release key'}
    Join-Path $releases $r.sha256
}
function Test-Release($dir,$r,[string]$slug) {
    Assert-Plain $dir
    $mf=Join-Path $dir 'manifest.json'
    $m=Read-Record $mf
    Assert-Descriptor $m
    if ($m.id -cne "game.$slug" -or (Get-FileHash -LiteralPath $mf).Hash -ne $r.manifest) {throw 'Manifest changed'}
    foreach ($field in 'version','driver','runtime','entry','title') {
        if ($m[$field] -cne $r[$field]) {throw "Unexpected $field"}
    }
    if ($m.files.Count -lt 1 -or $m.files.Count -gt 512) {throw 'Invalid resource count'}
    $seen=@{}
    foreach ($item in $m.files) {
        Assert-Path $item.path
        if ($m.runtime -eq 'arcade' -and $item.path -notmatch '\.(html|css|js|png|jpg|glb|wasm|wav|ogg|json|txt|md|doc)$|^LICENSE$') {throw 'Unsupported game resource'}
        if ($m.runtime -eq 'driver' -and $item.path -cnotin 'provider/plugin.json','provider/driver.exe') {throw 'Unexpected driver member'}
        if ($m.runtime -eq 'provider' -and $item.path -cnotin 'provider/plugin.json','provider/relay-plus.exe') {throw 'Unexpected provider file'}
        if ($m.runtime -eq 'kit' -and $item.path.Contains('/')) {throw 'Unexpected native path'}
        $seen.Add($item.path,$true)
        $file=$dir
        foreach ($part in $item.path.Split('/')) {$file=Join-Path $file $part;Assert-Plain $file}
        if ((Get-Item -LiteralPath $file).Length -ne $item.bytes -or (Get-FileHash -LiteralPath $file).Hash -ne $item.sha256) {throw "Damaged $($item.path)"}
    }
    $required=switch ($r.runtime) {
        'arcade' {'index.html','bundle.js'}
        'kit' {'kit.json','game-runtime.exe'}
        'driver' {'provider/plugin.json','provider/driver.exe'}
        'provider' {'provider/plugin.json','provider/relay-plus.exe'}
    }
    foreach ($name in $required) {if (!$seen.ContainsKey($name)) {throw "Missing $name"}}
    if ($m.runtime -ne 'arcade') {
        $native=Read-Record (Join-Path $dir $m.entry)
        if ($m.runtime -eq 'driver' -and ($native.entry -cne 'driver.exe' -or $native.version -cne $m.version -or
            $native.permissions.Count -ne 2 -or $native.permissions[0] -cne 'game.window' -or $native.permissions[1] -cne 'presentation.suggest')) {throw 'Unexpected driver permissions'}
        if ($native.id -cne $m.driver -or ($m.runtime -eq 'kit' -and $native.game -cne $slug) -or
            ($m.runtime -eq 'provider' -and $native.entry -cne 'relay-plus.exe')) {throw 'Native driver mismatch'}
    }
    if ($m.runtime -eq 'kit') {
        $pins=if (!$PSScriptRoot) {$env:ADAPTER_KIT_PINS -split '\r?\n'}
            elseif (Test-Path -LiteralPath "$PSScriptRoot/kit-pins.txt") {Get-Content "$PSScriptRoot/kit-pins.txt"}
            else {Get-Content "$PSScriptRoot/../target/pins/kit-pins.txt"}
        $pair="$($m.driver) $((Get-FileHash "$dir/game-runtime.exe").Hash) $((Get-FileHash "$dir/kit.json").Hash)"
        if ($pair -notin $pins) {throw '套件与当前陪玩版本不匹配，请使用同一批发行包'}
    }
    if ((Get-ChildItem -LiteralPath $dir -Recurse -File -Force).Count -ne $seen.Count+1) {throw 'Unlisted files'}
}
function Expand-Release($zip,$dir,$p) {
    $z=[IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $prefix=$p.id+'/'
        $remaining=if ($p.runtime -eq 'arcade') {128MB} else {256MB}
        $seen=@{}
        if ($z.Entries.Count -gt 513) {throw 'Too many entries'}
        foreach ($entry in $z.Entries) {
            if (!$entry.FullName.StartsWith($prefix,[StringComparison]::Ordinal) -or
                (($entry.ExternalAttributes -shr 16) -band 0xf000) -eq 0xa000) {throw 'Invalid archive member'}
            $rel=$entry.FullName.Substring($prefix.Length)
            $seen.Add($rel,$true)
            if ($rel -cne 'manifest.json') {Assert-Path $rel}
            elseif ($entry.Length -gt 1MB) {throw 'Oversized manifest'}
            $remaining-=$entry.Length
            if ($remaining -lt 0 -or $entry.Length -le 0) {throw 'Invalid length'}
            $path=Join-Path $dir $rel
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
            $inputStream=$entry.Open()
            try {
                $outputStream=[IO.File]::Open($path,'CreateNew','Write','None')
                try {Copy-Limited $inputStream $outputStream $entry.Length} finally {$outputStream.Dispose()}
            } finally {$inputStream.Dispose()}
        }
    } finally {$z.Dispose()}
}
function Remove-Release($dir) {
    if (!(Test-Path -LiteralPath $dir)) {return}
    Assert-Plain $releases
    Assert-Plain $dir
    $actual=(Resolve-Path -LiteralPath $dir).Path
    if ([IO.Path]::GetDirectoryName($actual) -ne $releases -or [IO.Path]::GetFileName($actual) -cnotmatch '^([0-9a-f]{64}|stage-[0-9a-f]{32})$') {throw 'Refusing unsafe cleanup'}
    foreach ($f in Get-ChildItem -LiteralPath $actual -Force -Recurse) {Assert-Plain $f.FullName}
    Remove-Item -LiteralPath $actual -Recurse -Force
}

foreach ($dir in (Split-Path $root),$root,$releases) {
    [void][IO.Directory]::CreateDirectory($dir)
    Assert-Plain $dir
}
function Read-Floor {
    if (Test-Path -LiteralPath $floorFile) {return (Read-Record $floorFile)}
    return @{sequence=0}
}
function Get-TrustedCatalog($envlp) {
    $floor=Read-Floor
    $release=Confirm-Release $envlp $floor.sequence
    if ($release.sequence -eq $floor.sequence -and $envlp.payload -cne $floor.payload) {throw '相同序号的目录内容已改变'}
    return $release
}
function Read-Source {
    $repo=Read-Record $source
    if ($repo.url -eq 'github') {
        $signed=Get-TrustedCatalog $repo.envelope
        $repo.games=@{}
        foreach ($item in $signed.plugins) {
            if ($item.kind -ceq 'game') {$repo.games.Add($item.id.Substring(5),$item)}
        }
    }
    return $repo
}
if ($Action -eq 'Auto') {
    if (!(Test-Path -LiteralPath $autoFile)) {return}
    $config=Read-Record $autoFile
    if (!$config.enabled) {
        if (!$Scheduled) {& $MyInvocation.MyCommand.ScriptBlock Online}
        return
    }
    if ($Scheduled -and [long]$config.next -gt [datetimeoffset]::UtcNow.ToUnixTimeSeconds()) {return}
    $invoke=$MyInvocation.MyCommand.ScriptBlock
    & $invoke Online
    $repo=Read-Source
    if ($repo.url -ne 'github') {throw '自动更新只支持签名源'}
    if (Test-Path -LiteralPath $index) {
        $installed=(Read-Record $index).games
        foreach ($key in $installed.Keys) {
            $slot=$installed[$key]
            $new=$repo.games[$key]
            if ($new -and $slot.active.signed -and !$slot.hold -and $slot.active.runtime -in 'arcade','driver' -and
                [version]$new.version -gt [version]$slot.active.version) {
                & $invoke Upgrade $key -Scheduled
            }
        }
    }
    if ((Read-Record $autoFile).enabled) {
        Write-Atomic $autoFile @{enabled=$true;next=[datetimeoffset]::UtcNow.AddHours(6).ToUnixTimeSeconds()}
    }
    '自动更新检查完成'
    return
}
if ($Action -eq 'Online') {$envelope=Get-SignedRelease $Tag}
$lock=[IO.File]::Open((Join-Path $root 'manager.lock'),'OpenOrCreate','ReadWrite','None')
$token=[guid]::NewGuid().ToString('N')
$tmp=Join-Path $root "$token.tmp"
$stage=Join-Path $releases "stage-$token"
try {
    $state=if (Test-Path -LiteralPath $index) {Read-Record $index} else {@{schema=1;games=@{}}}
    if ($state.schema -ne 1 -or $state.games -isnot [Collections.IDictionary]) {throw 'Broken state'}
    if ($Action -in 'EnableAuto','DisableAuto') {
        if ($Action -eq 'EnableAuto' -and (Read-Source).url -ne 'github') {throw '请先连接签名目录'}
        Write-Atomic $autoFile @{enabled=($Action -eq 'EnableAuto');next=0}
        "$Action OK"
        return
    }
    if ($Action -eq 'Status') {
        $repo=@{games=@{}}
        $warning=''
        if (Test-Path -LiteralPath $source) {
            try {$repo=Read-Source} catch {$warning=$_.Exception.Message}
        }
        $auto=(Test-Path -LiteralPath $autoFile) -and (Read-Record $autoFile).enabled
        $items=if ($repo.url -eq 'github') {(Get-TrustedCatalog $repo.envelope).plugins} else {@($repo.games.Values)}
        @{warning=$warning;tag=$repo.tag;auto=$auto;plugins=@($items);installed=$state.games}|ConvertTo-Json -Depth 14 -Compress
        return
    }
    if ($Action -in 'Connect','Online') {
        if ($Action -eq 'Online') {
            $c=Get-TrustedCatalog $envelope
        } else {
        if ($Catalog -notmatch '^https?://') {$Catalog=(Resolve-Path -LiteralPath $Catalog).Path}
        Receive-File $Catalog $tmp 1MB $Sha256
        $c=Read-Record $tmp
        }
        if ($c.format -ne 1 -or $c.plugins.Count -gt 256) {throw 'Invalid catalog'}
        $available=@{}
        $drivers=@{}
        foreach ($p in $c.plugins) {
            if ($p.kind -cne 'game') {continue}
            Assert-Descriptor $p
            if ($p.file -cne "$($p.id)-$($p.version).zip" -or $p.sha256 -cnotmatch '^[0-9a-f]{64}$' -or
                $p.bytes -lt 1 -or $p.bytes -gt 256MB) {throw 'Invalid download metadata'}
            $available.Add($p.id.Substring(5),$p)
            $drivers.Add($p.driver,$true)
        }
        if (!$available.Count) {throw 'Empty game catalog'}
        if ($Action -eq 'Online') {
            Write-Atomic $floorFile @{sequence=$c.sequence;payload=$envelope.payload}
            Write-Atomic $source @{url='github';tag=$c.tag;envelope=$envelope}
            "已验证签名 $($c.tag)"
        } else {
            Write-Atomic $source @{url=$Catalog;sha256=$Sha256;games=$available}
            Write-Atomic $autoFile @{enabled=$false;next=0}
        }
        "已连接 $($available.Count) 个游戏包"
        return
    }
    if ($Action -in 'List','Verify') {
        foreach ($key in ($state.games.Keys|Sort-Object)) {
            $r=$state.games[$key].active
            if ($Action -eq 'Verify') {Test-Release (Get-ReleaseDir $r) $r $key}
            "$key · $($r.title) $($r.version) [$($r.runtime)]"
        }
        if (!$state.games.Count) {'未安装游戏包'}
        return
    }
    if ($Action -in 'Available','Install','Upgrade') {
        if (!(Test-Path -LiteralPath $source)) {throw '请先通过 adapters.ps1 Connect 配置可信目录'}
        $repo=Read-Source
        if ($Action -eq 'Available') {
            foreach ($key in ($repo.games.Keys|Sort-Object)) {
                $p=$repo.games[$key]
                "$key · $($p.title) $($p.version) [$($p.runtime)]"
            }
            return
        }
    }
    if (!$Game) {throw 'Missing game slug'}
    $slot=$state.games[$Game]
    $remove=@()
    if ($Action -ne 'Install' -and !$slot) {throw '尚未安装'}
    if ($Action -eq 'Uninstall') {
        $remove=@($slot.active,$slot.previous)
        $state.games.Remove($Game)
    } elseif ($Action -eq 'Rollback') {
        if (!$slot.previous) {throw '没有可回退的版本'}
        Test-Release (Get-ReleaseDir $slot.previous) $slot.previous $Game
        $slot.hold=$true
        $slot.active,$slot.previous=$slot.previous,$slot.active
    } else {
        if ($Action -eq 'Install' -and $slot) {throw '请使用升级游戏'}
        $p=$repo.games[$Game]
        Assert-Descriptor $p
        if ($p.id -cne "game.$Game" -or $p.file -cne "$($p.id)-$($p.version).zip" -or $p.bytes -gt 256MB) {throw 'Invalid package'}
        if ($slot -and ([version]$p.version -le [version]$slot.active.version -or $p.driver -cne $slot.active.driver -or $p.runtime -cne $slot.active.runtime)) {throw '需要同一适配器的更高版本'}
        if ($slot.previous.version -eq $p.version -and $slot.previous.sha256 -ne $p.sha256) {throw 'Version digest conflict'}
        foreach ($key in $state.games.Keys) {
            if ($key -cne $Game -and $state.games[$key].active.driver -ceq $p.driver) {throw 'Duplicate driver'}
        }
        if ($Scheduled -and ($repo.url -ne 'github' -or !$slot.active.signed -or $slot.hold -or !(Read-Record $autoFile).enabled)) {throw '自动升级已暂停'}
        if ($repo.url -eq 'github') {
            Save-SignedAsset $p $tmp
        } else {
        $url=if ($repo.url -match '^https?://') {[uri]::new([uri]$repo.url,$p.file).AbsoluteUri}
             else {Join-Path (Split-Path -LiteralPath $repo.url) $p.file}
        Receive-File $url $tmp $p.bytes $p.sha256
        }
        if ((Get-Item -LiteralPath $tmp).Length -ne $p.bytes) {throw 'Truncated package'}
        Expand-Release $tmp $stage $p
        $r=@{signed=($repo.url -eq 'github');manifest=(Get-FileHash -LiteralPath "$stage/manifest.json").Hash.ToLowerInvariant()}
        foreach ($key in 'version','sha256','driver','runtime','entry','title') {$r[$key]=$p[$key]}
        Test-Release $stage $r $Game
        $dir=Get-ReleaseDir $r
        if (Test-Path -LiteralPath $dir) {Test-Release $dir $r $Game}
        else {[IO.Directory]::Move($stage,$dir)}
        $remove=@($slot.previous)
        $state.games[$Game]=@{active=$r;previous=$slot.active}
    }
    Write-Atomic $index $state
    foreach ($old in $remove) {
        if ($old -and $old.sha256 -ne $state.games[$Game].active.sha256) {
            try {Remove-Release (Get-ReleaseDir $old)} catch {Write-Warning "旧文件待清理 $($_.Exception.Message)"}
        }
    }
    "$Action $Game $($state.games[$Game].active.version) OK"
    if ($state.games[$Game].active.runtime -in 'kit','provider') {'请在陪玩菜单审查候选或安装提供方，下载不会自动授权运行。'}
} finally {
    $lock.Dispose()
    [IO.File]::Delete($tmp)
    Remove-Release $stage
}
