#requires -Version 7.4
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try{
    $base=Join-Path ([IO.Path]::GetTempPath()) ("pet-sdk-"+[guid]::NewGuid())
    foreach($d in 'src','game-sdk','tools','assets/calendar'){New-Item -ItemType Directory -Path "$base/$d"|Out-Null}
    Copy-Item -LiteralPath src/protocol.rs,src/service.rs,src/relay.rs,src/relay_classic.rs,src/relay_plus.rs,src/coach.rs,src/calendar_runtime.rs,src/calendar_solver.rs,src/policy_lab.rs,src/package_files.rs -Destination "$base/src"
    Copy-Item -LiteralPath game-sdk/Cargo.toml,game-sdk/Cargo.lock,game-sdk/train.rs,game-sdk/navigation.json -Destination "$base/game-sdk"
    Copy-Item -LiteralPath tools/stage-providers.ps1,tools/check-game-provider.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath assets/calendar/rows.json,assets/calendar/index.html,assets/calendar/bundle.js -Destination "$base/assets/calendar"
    Copy-Item -LiteralPath tools/calendar-bridge.js,tools/pack-calendar.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath src/source_runtime.rs,src/compiled_runtime.rs,src/orbit_runtime.rs,src/maze_runtime.rs,src/strike_runtime.rs,src/world_runtime.rs,src/ink_runtime.rs,src/race_runtime.rs,src/fruit_runtime.rs,src/arena_runtime.rs,src/cube_runtime.rs,src/paper_runtime.rs -Destination "$base/src"
    Copy-Item -LiteralPath assets/source,assets/orbit,assets/maze,assets/strike,assets/ink,assets/race,assets/fruit,assets/arena,assets/cube,assets/paper -Destination "$base/assets" -Recurse
    Copy-Item -LiteralPath tools/analyze-games.mjs,tools/source-compiler.js,tools/pack-source.mjs,tools/test-compiler.mjs,tools/group-bridge.js -Destination "$base/tools"
    Copy-Item -LiteralPath tools/game-skills.js,tools/skill-compiler.js,tools/pack-orbit.mjs,tools/test-skills.mjs,tools/orbit-bridge.js -Destination "$base/tools"
    Copy-Item -LiteralPath tools/world-compiler.js,tools/world-skills.js,tools/world-bridge.js,tools/check-world.mjs,tools/pack-world.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath tools/ink-compiler.js,tools/ink-skills.js,tools/check-h10.mjs,tools/check-race.mjs,tools/race-lab.js,tools/race-bridge.js,tools/race-compiler.js,tools/discover-driving.mjs,tools/diagnose-road.mjs,tools/discover-control.mjs,tools/interface-map.mjs,tools/control-hooks.mjs,tools/check-hooks.mjs,tools/course-lab.js,tools/course-probe.mjs,tools/blade-lab.js,tools/blade-compiler.js,tools/blade-bridge.js,tools/blade-probe.mjs,tools/arena-compiler.js,tools/arena-bridge.js,tools/arena-lab.js,tools/arena-probe.mjs,tools/world-graph.js,tools/explore-world.mjs,tools/probe-transitions.mjs,tools/cube-compiler.js,tools/cube-lab.js,tools/cube-bridge.js,tools/h14-probe.mjs,tools/h14-input.mjs,tools/horizon.js,tools/expedition.js,tools/table-compiler.js,tools/table-lab.js,tools/table-bridge.js,tools/squad.js,tools/team-hooks.mjs,tools/long-probe.mjs,tools/h15-probe.mjs,tools/plan-world.mjs -Destination "$base/tools"
    Copy-Item -LiteralPath docs/H15a.md,docs/H15.md,docs/H14.md,docs/H13.md,docs/H12.md,docs/H11.md,docs/H10.md,docs/H9.md,docs/H8.md,docs/H7.md -Destination $base
    Copy-Item -LiteralPath docs/GAME-POLICY-V2.md -Destination $base
    $guide=(Get-Content -Raw -LiteralPath docs/GAME-PROVIDER-SDK.md).Replace('(../src/','(src/')
    Set-Content -LiteralPath "$base/README.md" -Value ("[H15a 升级与研究验收](H15a.md)"+[Environment]::NewLine+"[H15 独立队友、长序列与纸上弹球](H15.md)"+[Environment]::NewLine+"[H14 空间协作与动作合成](H14.md)"+[Environment]::NewLine+"[H13 训练场与技能图谱](H13.md)"+[Environment]::NewLine+"[H12 课程学习与技能迁移](H12.md)"+[Environment]::NewLine+[Environment]::NewLine+$guide) -Encoding utf8
    New-Item -ItemType Directory -Force -Path dist|Out-Null
    Compress-Archive -Path "$base/*" -DestinationPath dist/Haiyue-Game-SDK-0.38.1.zip -Force
}finally{Pop-Location}
