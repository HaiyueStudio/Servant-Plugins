#requires -Version 7.4
# Use only disposable local files. Re-sign the test catalog to exercise checks below the ZIP digest.
$ErrorActionPreference='Stop'
$dist=(Resolve-Path "$PSScriptRoot/../dist").Path
$manager="$PSScriptRoot/../capabilities/game-companion/tools/adapters.ps1"
$work=Join-Path ([IO.Path]::GetTempPath()) ('servant-invalid-'+[guid]::NewGuid().ToString('N'))
$before=$env:LOCALAPPDATA
function Expect-Rejection([scriptblock]$Test,[string]$reason) {
    try {& $Test} catch {
        if ($_.Exception.Message -notmatch $reason) {throw}
        "PASS rejected $reason"
        return
    }
    throw "Expected rejection for $reason"
}
try {
    $env:LOCALAPPDATA=(New-Item -ItemType Directory -Path $work).FullName
    $p=(Get-Content "$dist/catalog.json" -Raw|ConvertFrom-Json).plugins|Where-Object id -eq 'game.pong'
    $catalog=Join-Path $work 'catalog.json'
    $index=Join-Path $work 'HaiyuePet/adapters/state.json'
    $file=Join-Path $work $p.file
    Expect-Rejection {& $manager Connect -Catalog "$dist/catalog.json" -Sha256 ('0'*64)} 'SHA256 mismatch'
    foreach ($case in 'unsafe','duplicate','resource','identity','valid') {
        Copy-Item -LiteralPath "$dist/$($p.file)" -Destination $file -Force
        $zip=[IO.Compression.ZipFile]::Open($file,'Update')
        try {
            $entry=switch ($case) {
                'unsafe' {'game.pong/../escape.txt'}
                'duplicate' {'game.pong/INDEX.html'}
                'resource' {$zip.GetEntry('game.pong/bundle.js').Delete();'game.pong/bundle.js'}
            }
            if ($entry) {
                $s=$zip.CreateEntry($entry).Open()
                try {$s.WriteByte(65)} finally {$s.Dispose()}
            }
        } finally {$zip.Dispose()}
        $p.bytes=(Get-Item $file).Length
        $p.sha256=(Get-FileHash $file).Hash.ToLowerInvariant()
        $p.driver=if ($case -eq 'identity') {'wrong-v1'} else {'pong-v1'}
        [IO.File]::WriteAllText($catalog,(@{format=1;plugins=@($p)}|ConvertTo-Json -Depth 8))
        & $manager Connect -Catalog $catalog -Sha256 (Get-FileHash $catalog).Hash
        if ($case -eq 'valid') {break}
        $reason=@{unsafe='Unsafe path';duplicate='already|重复|已添加|same key';resource='Damaged';identity='Unexpected driver'}[$case]
        Expect-Rejection {& $manager Install pong} $reason
        if ((Test-Path $index) -or (Get-ChildItem "$work/HaiyuePet/adapters/releases" -Force)) {throw 'Rejected archive left state'}
    }
    & $manager Install pong
    Expect-Rejection {& $manager Upgrade pong} '更高版本'
    Expect-Rejection {& $manager Rollback pong} '没有可回退'
    $hash=(Get-Content $index -Raw|ConvertFrom-Json).games.pong.active.sha256
    [IO.File]::AppendAllText("$work/HaiyuePet/adapters/releases/$hash/bundle.js",'changed')
    Expect-Rejection {& $manager Verify} 'Damaged'
    & $manager Uninstall pong
} finally {$env:LOCALAPPDATA=$before}
