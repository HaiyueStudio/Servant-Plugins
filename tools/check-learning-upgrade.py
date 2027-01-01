"""Optional offline test with the original P08 preview archives, never the user's profile."""
from contextlib import closing
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import zipfile

from play_session import Session

DIST = Path(__file__).resolve().parent.parent / 'dist'
BASE = 'play-0.46.0.zip'
ARCHIVES = {
    BASE: '1818c775377754b65b373a4e7ac34cad8d7412c0c84f5820d9f28385c7c42151',
    'game.whale-maker-1.2.0.zip': '8da5690bcaff6e6adfc1ed2d1e23814e7a5ad90b437658ced1ece8f0e848ebff',
    'game.dafeiyu-1.1.0.zip': '35f6db29aea9c9956a6c1d861ec5c91af3ddbdc408f0265efa084832ba780e89',
}
GAMES = {'dafeiyu': '大肥鱼', 'whale-maker': '鲸屿制造'}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validate_scope(exe, command, keyword=None, actor='whale/fixture'):
    session = Session(actor, exe)
    try:
        result = session.call(command)
        text = session.wait(keyword) if keyword else result['notice']
        print(actor, command, text, flush=True)
        return text
    finally:
        session.close()


def exercise(work):
    os.environ['LOCALAPPDATA'] = str(work / 'profile')
    os.environ['WEBVIEW2_USER_DATA_FOLDER'] = str(work / 'webview')
    current = DIST / 'catalog.json'
    packages = {p['id']: p for p in json.loads(current.read_text(encoding='utf-8'))['plugins']}
    old = []
    for filename, pin in ARCHIVES.items():
        src = DIST / filename
        if digest(src) != pin:
            raise ValueError('Unexpected fixture digest ' + filename)
        if filename != BASE:
            shutil.copyfile(src, work / filename)
            desc = dict(packages[filename.rsplit('-', 1)[0]])
            desc.update(file=filename, sha256=pin, bytes=src.stat().st_size,
                        version=filename.rsplit('-', 1)[1][:-4])
            old.append(desc)
    legacy = work / 'legacy.json'
    legacy.write_text(json.dumps(dict(format=1, plugins=old)), encoding='utf-8')

    def activate(path, folder, pin):
        if digest(path) != pin:
            raise ValueError('Package changed')
        root = work / folder
        with zipfile.ZipFile(path) as archive:
            archive.extractall(root)
        return root / 'play/dist/servant-play.exe'

    def run(tool, *args):
        script = exe.parent.parent / 'tools' / (tool + '.ps1')
        subprocess.run(['pwsh', '-NoProfile', '-File', script, *args], check=True)

    def connect(catalog):
        run('adapters', 'Connect', '-Catalog', catalog, '-Sha256', digest(catalog))

    exe = activate(DIST / BASE, 'old', ARCHIVES[BASE])
    original = exe
    run('register', 'Install')
    connect(legacy)
    for slug in GAMES:
        run('adapters', 'Install', slug)
    subprocess.run([sys.executable, '-X', 'utf8', Path(__file__).with_name('check-grid.py'),
                    exe, work / 'routes', '--assist', '--retain-fixture'], check=True)
    assert '已采用' in validate_scope(exe, '自迭代游戏 鲸屿制造')
    db = work / 'profile/HaiyuePet/adapters/skills.sqlite3'
    with closing(sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)) as con:
        assert not con.execute("SELECT name FROM sqlite_master WHERE name='driver_evidence'").fetchone()
    old_scene = validate_scope(exe, '陪我玩大肥鱼', '路线')
    assert re.search(r'探索 7 · 节奏 [0-9]+', old_scene)
    pkg = packages['play']
    exe = activate(DIST / pkg['file'], 'new', pkg['sha256'])
    run('register', 'Install')
    legacy_report=validate_scope(exe,'学习报告 大肥鱼')
    assert '不会从旧汇总推算' in validate_scope(exe,'实战图 大肥鱼')
    assert '旧评测缺少分组证据' in validate_scope(exe,'评测图 大肥鱼')
    assert not (work/'profile/HaiyuePet/tools/once').exists()
    print('PASS no fabricated chart from old summaries or unpaired evidence')
    assert '旧记录缺少分组证据' in legacy_report and '旧记录仅保留汇总' in legacy_report,legacy_report
    assert validate_scope(exe, '陪我玩大肥鱼', '路线') == old_scene
    assert '23 / 43 / 67' in validate_scope(exe, '陪我玩鲸屿制造', '已载入训练策略')
    assert '已回退' in validate_scope(exe, '回退训练 大肥鱼')
    assert '24 局对照' in validate_scope(exe, '自迭代游戏 大肥鱼')
    assert validate_scope(exe, '陪我玩大肥鱼', '路线') == old_scene

    connect(current)
    for slug, name in GAMES.items():
        run('adapters', 'Upgrade', slug)
        report=validate_scope(exe,'学习报告 ' + name)
        assert '尚无有效对局' in report and '暂无训练记录' in report,report
        keyword = '路线' if slug == 'dafeiyu' else '基础策略'
        fresh = validate_scope(exe, '陪我玩' + name, keyword)
        if slug == 'dafeiyu':
            assert '探索 135 · 节奏 默认' in fresh
        result = validate_scope(exe, '自迭代游戏 ' + name)
        assert '退步 0 局 · 已采用' in result
        assert validate_scope(exe, '陪我玩' + name, keyword, 'maple/fixture') == fresh
    assert '探索 7 · 节奏 默认' in validate_scope(exe, '陪我玩大肥鱼', '路线')
    assert '已回退' in validate_scope(exe, '回退训练 鲸屿制造')
    assert '20 / 43 / 67' in validate_scope(exe, '陪我玩鲸屿制造', '已载入训练策略')
    for slug in GAMES:
        run('adapters', 'Rollback', slug)
    assert validate_scope(exe, '陪我玩大肥鱼', '路线') == old_scene
    assert '23 / 43 / 67' in validate_scope(exe, '陪我玩鲸屿制造', '已载入训练策略')
    restored=validate_scope(exe,'学习报告 大肥鱼')
    exported=validate_scope(exe,'导出评测 大肥鱼')
    path=Path(exported.splitlines()[-1])
    assert path.is_relative_to(work/'profile/HaiyuePet/play/exports')
    rows=path.read_text(encoding='utf-8-sig').splitlines()
    assert '随机抽样' in rows[0] and rows[1].startswith('对照 24局') and rows[2].startswith('留出 24局')
    print('PASS rollback reselects the original 24+24 random evidence')
    assert '旧记录仅保留汇总' in restored and '随机抽样' in restored,restored
    print('PASS legacy evidence and scoped upgrade reports',flush=True)
    exe = original
    run('register', 'Install')
    assert validate_scope(exe, '陪我玩大肥鱼', '路线') == old_scene
    for slug in GAMES:
        run('adapters', 'Uninstall', slug)
    run('register', 'Uninstall')
    print('PASS original preview, policy and pace migration, adapter and base rollback')


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('Test requires assertions')
    with tempfile.TemporaryDirectory(prefix='servant-play-upgrade-') as root:
        exercise(Path(root))
