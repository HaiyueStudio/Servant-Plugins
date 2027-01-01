"""Ensure the live SDK example can be generated in a disposable workspace."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]


def verify(work):
    for pattern in ['package*.json', 'tools/*.mjs', 'tools/pack.ps1', 'tools/forge/*.mjs',
                    'packages/plugin-sdk/*.mjs', 'packages/plugin-sdk/rust/*.rs',
                    'games/tide-rescue/*.*', 'games/tide-rescue/src/*.rs']:
        for src in ROOT.glob(pattern):
            if src.is_file():
                dest = work/src.relative_to(ROOT)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(src, dest)

    env = dict(os.environ, CARGO_NET_OFFLINE='true', LOCALAPPDATA=str(work/'profile'))
    # Preserve the user's configured caches while isolating the game state.
    for var, name in [('CARGO_HOME', '.cargo'), ('RUSTUP_HOME', '.rustup')]:
        env.setdefault(var, str(Path.home()/name))
    subprocess.run(['node','tools/forge.mjs','--new','lagoon-demo','环礁演习'],
                   cwd=work, env=env, check=True, timeout=240)
    report = json.loads((work/'dist/forge-lagoon-demo.json').read_bytes())
    assert report['status'] == 'ready' and report['example'] == 'tide-rescue'
    target = work/'games/lagoon-demo'
    version = json.loads((target/'package.json').read_bytes())['version']
    package = target/f'target/out/game.lagoon-demo-{version}.zip'
    with ZipFile(package) as z:
        desc = json.loads(z.read('game.lagoon-demo/provider/plugin.json'))
        assert desc['id'] == 'adapter.lagoon-demo' and desc['version'] == version
        assert set(desc['permissions']) == {'game.window', 'presentation.suggest'}
        binary = work/'driver.exe'
        binary.write_bytes(z.read('game.lagoon-demo/provider/driver.exe'))

    def request(**params):
        data = work/'input.json'
        data.write_text(json.dumps(params), encoding='utf-8')
        response = subprocess.check_output([binary, '--standalone','--input',data], cwd=work, env=env, timeout=15)
        result, = json.loads(response)
        return result
    legacy = request(op='catalog')
    assert 'cooperation_api' not in legacy
    modern = request(op='catalog', cooperation_api=1)
    assert modern.pop('cooperation_api') == 1 and modern == legacy
    game, = modern['games']
    assert game['name'] == '环礁演习' and game['id'] == 'lagoon-demo'
    assert len(request(op='train', api=1, budget=2048)) == 3
    print('PASS generated SDK example, locked build, archive, identity, optional feedback, standalone training',
          hashlib.sha256(package.read_bytes()).hexdigest())


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    (ROOT/'target').mkdir(exist_ok=True)
    with TemporaryDirectory(dir=ROOT/'target', prefix='example-test-') as tmp:
        verify(Path(tmp))
