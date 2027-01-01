#requires -Version 7.4
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try{
    $root=Join-Path ([IO.Path]::GetTempPath()) ("pet-sdk-"+[guid]::NewGuid())
    $base=Join-Path $root 'capabilities/game-companion'
    New-Item -ItemType Directory -Path "$root/packages/plugin-sdk" -Force|Out-Null
    Copy-Item -LiteralPath ../../packages/plugin-sdk/rust -Destination "$root/packages/plugin-sdk" -Recurse
    foreach ($dir in Get-ChildItem ../../games -Directory) {
        $pkg=Get-Content "$($dir.FullName)/package.json" -Raw|ConvertFrom-Json
        if ($pkg.servant.runtime -notin 'kit','provider','driver') {continue}
        $dest=New-Item -ItemType Directory -Path "$root/games/$($dir.Name)" -Force
        Copy-Item -LiteralPath "$($dir.FullName)/src" -Destination $dest -Recurse
        if ($pkg.servant.runtime -eq 'driver') {
            foreach ($file in 'Cargo.lock','Cargo.toml') {Copy-Item -LiteralPath "$($dir.FullName)/$file" -Destination $dest}
        }
    }
    foreach($d in 'src','game-sdk','tools','assets/calendar'){New-Item -ItemType Directory -Path "$base/$d"|Out-Null}
    Copy-Item -LiteralPath src/protocol.rs,src/service.rs,src/relay_classic.rs,src/relay_plus.rs,src/calendar_runtime.rs,src/policy_lab.rs,src/package_files.rs -Destination "$base/src"
    Copy-Item -LiteralPath game-sdk/Cargo.toml,game-sdk/Cargo.lock,game-sdk/train.rs,game-sdk/navigation.json -Destination "$base/game-sdk"
    Copy-Item -LiteralPath tools/stage-providers.ps1,tools/check-game-provider.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath assets/calendar/rows.json,assets/calendar/index.html,assets/calendar/bundle.js -Destination "$base/assets/calendar"
    Copy-Item -LiteralPath tools/calendar-bridge.js,tools/pack-calendar.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath src/source_runtime.rs,src/compiled_runtime.rs,src/orbit_runtime.rs,src/maze_runtime.rs,src/strike_runtime.rs,src/world_runtime.rs,src/ink_runtime.rs,src/race_runtime.rs,src/fruit_runtime.rs,src/arena_runtime.rs,src/cube_runtime.rs,src/paper_runtime.rs -Destination "$base/src"
    Copy-Item -LiteralPath assets/source,assets/orbit,assets/maze,assets/strike,assets/ink,assets/race,assets/fruit,assets/arena,assets/cube,assets/paper -Destination "$base/assets" -Recurse
    Copy-Item -LiteralPath tools/analyze-games.mjs,tools/source-compiler.js,tools/pack-source.mjs,tools/test-compiler.mjs,tools/group-bridge.js -Destination "$base/tools"
    Copy-Item -LiteralPath tools/game-skills.js,tools/skill-compiler.js,tools/pack-orbit.mjs,tools/test-skills.mjs,tools/orbit-bridge.js -Destination "$base/tools"
    Copy-Item -LiteralPath tools/world-compiler.js,tools/world-skills.js,tools/world-bridge.js,tools/check-world.mjs,tools/pack-world.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath tools/ink-compiler.js,tools/ink-skills.js,tools/check-h10.mjs,tools/check-race.mjs,tools/race-bridge.js,tools/race-compiler.js,tools/discover-driving.mjs,tools/diagnose-road.mjs,tools/discover-control.mjs,tools/interface-map.mjs,tools/control-hooks.mjs,tools/check-hooks.mjs,tools/course-lab.js,tools/course-probe.mjs,tools/blade-compiler.js,tools/blade-bridge.js,tools/blade-probe.mjs,tools/arena-compiler.js,tools/arena-bridge.js,tools/arena-probe.mjs,tools/world-graph.js,tools/explore-world.mjs,tools/probe-transitions.mjs,tools/cube-compiler.js,tools/cube-bridge.js,tools/h14-probe.mjs,tools/h14-input.mjs,tools/horizon.js,tools/expedition.js,tools/table-compiler.js,tools/table-bridge.js,tools/squad.js,tools/team-hooks.mjs,tools/long-probe.mjs,tools/h15-probe.mjs,tools/plan-world.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath docs/H15a.md,docs/H15.md,docs/H14.md,docs/H13.md,docs/H12.md,docs/H11.md,docs/H10.md,docs/H9.md,docs/H8.md,docs/H7.md -Destination $base
    $guide=@"
# Servant 游戏开发套件

独立驱动示例在 games/valley-of-light 与 games/tide-rescue。进入任一示例目录执行 cargo test --release --locked。
原生套件保留仓库的相对路径。从 capabilities/game-companion/game-sdk 执行 cargo build --release --locked --all-features。
开发向导、签名发行和完整的游戏源码测试请使用 Servant-Plugins 工作区，接入步骤见 P04.md。
"@
    Set-Content -LiteralPath "$root/README.md" -Value $guide -Encoding utf8
    Copy-Item -LiteralPath ../../P04.md -Destination $root
    Push-Location "$base/game-sdk"
    try {
        & cargo check --locked --all-features --all-targets --target-dir "$PSScriptRoot/../target/sdk-check"
        if ($LASTEXITCODE) {throw 'Exported SDK failed to compile'}
    } finally {Pop-Location}
    New-Item -ItemType Directory -Force -Path dist|Out-Null
    $version=(Get-Content package.json -Raw|ConvertFrom-Json).version
    Compress-Archive -Path "$root/*" -DestinationPath "dist/Haiyue-Game-SDK-$version.zip" -Force
}finally{Pop-Location}
