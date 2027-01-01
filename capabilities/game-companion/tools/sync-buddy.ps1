#requires -Version 7.4
param([string]$Games="$PSScriptRoot\..\..\..\..\Games",[switch]$Built)
$ErrorActionPreference='Stop'
$target=Join-Path $PSScriptRoot '..\assets\arcade'
Push-Location $Games
try{
    if(!$Built){
        foreach($name in 'guobiao-mahjong','ink-twin','frontline-fps','billiards','billiards-3d','entanglement-path','spider-solitaire','2048','sokoban-3d','sudoku','match-3','tetris','minesweeper','icosahedron-minesweeper'){
            npm run build:target -- "game:$name"
            if($LASTEXITCODE){throw "Cannot build $name"}
        }
        npm run build:target -- game:pong
        if($LASTEXITCODE){throw 'Cannot build pong'}
        npm run build:target -- game:tank-battle
        if($LASTEXITCODE){throw 'Cannot build tank-battle'}
    }
    foreach($game in 'tank-battle','pong','guobiao-mahjong','ink-twin','frontline-fps','billiards','billiards-3d','entanglement-path','spider-solitaire','2048','sokoban-3d','sudoku','match-3','tetris','minesweeper','icosahedron-minesweeper'){
        if(!(Select-String -LiteralPath "games/$game/bundle.js" -Pattern 'petPolicyBytes' -Quiet)){throw "Outdated policy adapter in $game. Rebuild Games first."}
    }
    $src='games\tank-battle'
    if(!(Select-String -LiteralPath "$src\bundle.js" -Pattern 'tank-v1' -Quiet)){throw 'Expected cooperative game build'}
    New-Item -Force -ItemType Directory "$target\assets"|Out-Null
    if(!(Select-String -LiteralPath 'games/pong/bundle.js' -Pattern 'pong-v1' -Quiet)){throw 'Expected pong companion build'}
    New-Item -Force -ItemType Directory "$target/pong"|Out-Null
    Copy-Item -LiteralPath games/pong/bundle.js -Destination "$target/pong/bundle.js" -Force
    $resources=@(
        'guobiao-mahjong/index.html'
        'guobiao-mahjong/bundle.js'
        'guobiao-mahjong/ai/mahjong.worker.js'
        'guobiao-mahjong/ai/coach.worker.js'
        'guobiao-mahjong/assets/mcr.wasm'
        'guobiao-mahjong/assets/tiles-atlas.png'
        'guobiao-mahjong/assets/tiles-normal-v1.png'
        'guobiao-mahjong/assets/ui-backdrop-v1.png'
        'guobiao-mahjong/assets/ui-drawer-v1.png'
        'guobiao-mahjong/assets/ui-ranking-v1.png'
        'guobiao-mahjong/assets/tablecloth-emerald-v1.png'
        'guobiao-mahjong/assets/wind-beasts-v1.png'
        'ink-twin/index.html'
        'ink-twin/style.css'
        'ink-twin/bundle.js'
        'ink-twin/plan.worker.js'
        'ink-twin/assets/brush-digits.fnt.json'
        'ink-twin/assets/brush-digits.png'
        'ink-twin/assets/xuan-paper.png'
    )
    $extra=@('frontline-fps','billiards','billiards-3d','entanglement-path','spider-solitaire','2048','sokoban-3d','sudoku','match-3','tetris','minesweeper','icosahedron-minesweeper')
    $resources+=@('sudoku/logic.worker.js','sudoku/config.json','tetris/config.json','minesweeper/config.json','2048/config.json','sokoban-3d/levels.json','2048/rendering/TileTexture.worker.js')
    foreach($file in Get-ChildItem games/2048/assets -File){
        if($file.Extension -in '.wav','.png'){$resources+="2048/assets/$($file.Name)"}
    }
    foreach($file in Get-ChildItem games/sokoban-3d/assets/textures/*.jpg){$resources+="sokoban-3d/assets/textures/$($file.Name)"}
    Copy-Item games/sokoban-3d/THIRD_PARTY_NOTICES.md "$target/Sokoban-NOTICES.md" -Force
    Copy-Item games/sokoban-3d/assets/levels/sasquatch-iii.txt "$target/sasquatch-iii.txt" -Force
    foreach($n in 'minesweeper','icosahedron-minesweeper'){
        foreach($res in 'assets/titanium-albedo.png','assets/orbit-gui.png','assets/audio/flag.wav','assets/audio/explosion.wav','assets/audio/click.wav','assets/audio/button.wav'){$resources+="$n/$res"}
    }
    foreach($name in $extra){$resources+=@("$name/index.html","$name/bundle.js")}
    foreach($file in 'levels.json','terrain-raster.worker.js','assets/icon-128.png','assets/sfx.ogg','assets/Turn0.ogg','assets/Turn1.ogg','assets/Turn2.ogg','assets/end-game.ogg'){
        $resources+="entanglement-path/$file"
    }
    foreach($file in 'scroll-topdown-map.png','ui-atlas.png','digits.png','digits.json','title-qianmo.png','rotate-brush.png','terrain-topdown-atlas.png','terrain-connectors.png'){
        $resources+="entanglement-path/assets/ink/$file"
    }
    $modelRoot=(Resolve-Path 'games/frontline-fps/assets').Path
    foreach($f in Get-ChildItem $modelRoot -File -Recurse){
        if($f.Extension -notin '.wav','.png','.glb','.doc','.json','.txt'){continue}
        $resources+='frontline-fps/assets/'+[IO.Path]::GetRelativePath($modelRoot,$f.FullName).Replace('\','/')
    }
    foreach($key in $resources){
        $dest=Join-Path $target $key
        New-Item -Force -ItemType Directory (Split-Path $dest -Parent)|Out-Null
        Copy-Item -LiteralPath "games/$key" -Destination $dest -Force
    }
    foreach($check in 'guobiao-mahjong','ink-twin','frontline-fps','billiards','billiards-3d','entanglement-path','spider-solitaire','2048','sokoban-3d','sudoku','match-3','tetris','minesweeper','icosahedron-minesweeper'){
        $protocol=@{'ink-twin'='ink-v1';'guobiao-mahjong'='mcr-v1';'frontline-fps'='fps-v1';'billiards'='pool-v1';'billiards-3d'='pool3-v1';'entanglement-path'='path-v1';'spider-solitaire'='spider-v1';'2048'='merge-v1';'sokoban-3d'='crate-v1';'sudoku'='sudoku-v1';'match-3'='gems-v1';'tetris'='blocks-v1';'minesweeper'='mine-v1';'icosahedron-minesweeper'='globe-v1'}[$check]
        if(!(Select-String -LiteralPath "$target/$check/bundle.js" -Pattern $protocol -Quiet)){throw "Missing companion in $check"}
    }
    foreach($name in @('guobiao-mahjong')+$extra){
    $htmlPath="$target/$name/index.html"
    $html=Get-Content -Raw -Encoding utf8 -LiteralPath $htmlPath
    if($html -notmatch '(?s)<style>(.*?)</style>'){throw "Expected local $name styles"}
    Set-Content -LiteralPath "$target/$name/style.css" -Value $Matches[1] -Encoding utf8
    Set-Content -LiteralPath $htmlPath -Value ($html.Replace($Matches[0],'<link rel="stylesheet" href="./style.css">')) -Encoding utf8
    }
    # Generate an exact local allowlist. No filesystem reads by the running game.
    $mime=@{'.jpg'='image/jpeg';'.ogg'='audio/ogg';'.js'='text/javascript';'.css'='text/css';'.html'='text/html; charset=utf-8';'.png'='image/png';'.wav'='audio/wav';'.glb'='model/gltf-binary'}
    $paths=$resources+@($extra|ForEach-Object {"$_/style.css"})
    $arms=foreach($key in $paths|Sort-Object -Unique){
        $type=$mime[[IO.Path]::GetExtension($key)]
        if($key -in 'sudoku/config.json','tetris/config.json','minesweeper/config.json','2048/config.json','sokoban-3d/levels.json','entanglement-path/levels.json','entanglement-path/assets/ink/digits.json'){$type='application/json'}
        if($type -and $key.Split('/')[0] -in $extra){
            if($key -notmatch '^[a-zA-Z0-9./_-]+$'){throw "Unexpected path $key"}
            '    "/'+$key+'" => ("'+$type+'", include_bytes!("'+$key+'") as &''static [u8]),'
        }
    }
    @('match path {')+$arms+@('    _ => return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap(),','}') | Set-Content -Encoding utf8 "$target/squad.rs"
    Copy-Item -LiteralPath games/guobiao-mahjong/vendor/mahjong-algorithm/LICENSE -Destination "$target/Mahjong-LICENSE.txt" -Force
    node scripts/build-companion.mjs "$target/planner.js" "$PSScriptRoot/../brain/worker.mjs"
    if($LASTEXITCODE){throw 'Cannot build Pet planner'}
    node scripts/build-companion.mjs "$target/worker.js"
    if($LASTEXITCODE){throw 'Cannot build the simulation worker'}
    Copy-Item -LiteralPath LICENSE -Destination "$target/LICENSE" -Force
    Copy-Item -LiteralPath "site/game-host.js" -Destination "$target/game-host.js" -Force
    foreach($key in 'index.html','style.css','bundle.js','assets/atlas.png','assets/mobile-atlas.png'){
        Copy-Item -LiteralPath (Join-Path $src $key) -Destination (Join-Path $target $key) -Force
    }
}finally{Pop-Location}
