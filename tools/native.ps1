# Source-to-archive mapping for a single Rust target. Aggregate releases also verify build pins.
function Add-NativeGame($pkg,[string]$play) {
    $driver=$pkg.servant.driver
    $provider=$pkg.servant.runtime -eq 'provider'
    $name=switch ($driver) {
        'local.jigsaw' {'source'}
        'local.glass' {'orbit'}
        'orbital.relay' {'relay-plus'}
        default {
            if ($driver -cnotmatch '^local\.([a-z0-9-]+)$') {throw 'Unknown native target'}
            $Matches[1]
        }
    }
    $bin=if ($provider) {$name} else {"$name-runtime"}
    $exe="$play/target/release/$bin.exe"
    if ($env:SERVANT_PREBUILT -ne '1') {
        Push-Location $play
        try {
            & cargo build --release --locked --target-dir target --bin $bin
            if ($LASTEXITCODE) {throw "Failed target $bin"}
        } finally {Pop-Location}
    }
    $out=(New-Item -ItemType Directory -Force -Path target).FullName
    if ($provider) {
        $raw=(& $exe --describe|Out-String).Trim()
        if ($LASTEXITCODE -or ($raw|ConvertFrom-Json).entry -ne "$bin.exe") {throw 'Wrong provider'}
        [IO.File]::WriteAllText("$out/plugin.json",$raw)
        Add-PluginFile $exe "provider/$bin.exe"
        Add-PluginFile "$out/plugin.json" 'provider/plugin.json'
        return
    }
    $manifest="$play/assets/$name/kit.json"
    if ($driver -eq 'local.calendar') {
        $raw=(& $exe --kit|Out-String).Trim()
        if ($LASTEXITCODE) {throw 'Failed kit generation'}
        $manifest="$out/kit.json"
        [IO.File]::WriteAllText($manifest,$raw)
    } else {
        foreach ($license in 'LICENSE.txt','ThirdPartyNoticeText.txt') {
            Add-PluginFile "$play/assets/source/$license" $license
        }
    }
    if ($driver -eq 'local.ink') {Add-PluginFile "$play/assets/ink/THIRD_PARTY_NOTICES.txt" 'THIRD_PARTY_NOTICES.txt'}
    if ($driver -eq 'local.maze') {Add-PluginFile "$play/assets/maze/assets/HYA-FONT-LICENSE.txt" 'HYA-FONT-LICENSE.txt'}
    if ($env:SERVANT_PREBUILT -eq '1') {
        $expected="$driver $((Get-FileHash $exe).Hash) $((Get-FileHash $manifest).Hash)"
        if ($expected -notin (Get-Content "$play/target/pins/kit-pins.txt")) {throw "Unverified kit $driver"}
    }
    Add-PluginFile $manifest 'kit.json'
    Add-PluginFile $exe 'game-runtime.exe'
}
