"""Offline, disposable preview installation and first-run smoke test on Windows."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from zipfile import ZipFile

BASE=Path(__file__).resolve().parents[1]
GAMES=['whale-maker','dafeiyu','tide-rescue']


def run(cmd,env,*,ok=True,timeout=90):
    job=subprocess.run(cmd,env=env,cwd=env['LOCALAPPDATA'],timeout=timeout,
                       capture_output=True,encoding='utf-8')
    assert (job.returncode==0)==ok,(job.returncode,job.stdout[-900:],job.stderr[-900:])
    return job.stdout if ok else job.stderr


def read(path):
    return json.loads(path.read_bytes())


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def exercise(tmp):
    scratch=tmp/'Local 数据'
    scratch.mkdir()
    env=dict(os.environ,LOCALAPPDATA=str(scratch),WEBVIEW2_USER_DATA_FOLDER=str(tmp/'webview'))
    ps=['pwsh','-NoProfile','-STA','-File']
    pack=[*ps,BASE/'tools/pack-preview.ps1']
    def build():
        output=run(pack,env)
        archive=Path(re.search(r'^Kit (.+)$',output,re.M)[1])
        assert archive.resolve().parent==BASE/'dist'
        assert sha(archive).upper()==re.search(r'^SHA256 (\w+)$',output,re.M)[1]
        return archive
    kit=build()
    assert kit==build()
    loc=tmp/'本地 预览 [P08]'
    with ZipFile(kit) as bundle:
        files=set(bundle.namelist())
        assert len(files)==len(bundle.infolist())==20
        assert all('..' not in f and re.fullmatch(r'[\w./-]+',f) and not f.startswith('/') for f in files)
        catalog=json.loads(bundle.read('dist/catalog.json'))
        assert [p['id'] for p in catalog['plugins']]==['tools','play',*('game.'+g for g in GAMES)]
        expected={'Install.ps1','README.txt','HaiyuePet.exe','dist/catalog.json',
                  'tools/preview.ps1','tools/guide.ps1','tools/guide.json','tools/run-preview.ps1',
                  'tools/shortcuts.ps1','packages/appearance-hya/install.ps1','packages/appearance-hya/gallery.ps1'}
        expected.update('dist/'+p['file'] for p in catalog['plugins'])
        prefix='dist/appearance/repository/'
        art=json.loads(bundle.read(prefix+'index.json'))
        assert sorted(p['id'] for p in art['assets'])==['haiyue.maple','haiyue.whale']
        expected.add(prefix+'index.json')
        expected.update(prefix+p['file'] for p in [art['provider'],*art['assets']])
        assert files==expected
        bundle.extractall(loc)
    print('PASS reproducible kit, explicit file set, two avatars and three adapters',kit.name,flush=True)
    setup=[*ps,loc/'Install.ps1']
    assert 'Verified 19' in run([*setup,'-VerifyOnly'],env)
    src=loc/'tools/guide.json'
    data=src.read_bytes()
    src.write_bytes(data[:-1]+b'!')
    assert 'guide.json' in run(setup,env,ok=False)
    src.unlink()
    assert 'guide.json' in run(setup,env,ok=False)
    src.write_bytes(data)
    extra=loc/'accidental.txt'
    extra.write_text('unexpected',encoding='utf-8')
    assert 'accidental.txt' in run(setup,env,ok=False)
    extra.unlink()
    assert not (scratch/'Servant-Preview').exists()
    print('PASS verification, same-size change, missing file and unlisted input before installation',flush=True)

    def install():
        result=run(setup,env)
        assert 'Verified 20 static files' in result and 'preview=True' in result
        assert result.count('learning disabled')==3
        directory=Path(re.search(r'^Preview (.+)/Start.ps1$',result,re.M)[1])
        assert directory.parent==scratch/'Servant-Preview'
        return directory
    first=install()
    marker=first/'profile'/'fixture-only'
    marker.write_text('retained',encoding='utf-8')
    second=install()
    loc.rename(tmp/'source-offline')
    assert first!=second and marker.read_text()=='retained' and not (second/'profile/fixture-only').exists()
    assert not (scratch/'HaiyuePet').exists()
    print('PASS fresh installs, existing profile unchanged, setup source detached',flush=True)
    for preview in (first,second):
        path=preview/'profile/HaiyuePet'
        source=read(path/'adapters/source.json')
        assert Path(source['url'])==preview/'games/catalog.json'
        assert sha(preview/'games/catalog.json')==source['sha256'].lower()
        assert set(source['games'])==set(GAMES)
        for cap in ('tools','play'):
            mapping=read(path/'extensions'/(cap+'.json'))
            exe=Path(mapping['executable'])
            assert exe.is_relative_to(preview/cap) and sha(exe)==mapping['sha256'].lower()
        assert 'Verified 20' in run([*ps,preview/'Start.ps1','-VerifyOnly'],env)

    script=first/'guide.json'
    original=script.read_bytes()
    script.write_bytes(original+b' ')
    assert 'guide.json' in run([*ps,first/'Start.ps1','-VerifyOnly'],env,ok=False)
    script.write_bytes(original)
    assert 'Verified 20' in run([*ps,first/'Start.ps1','-VerifyOnly'],env)
    print('PASS installed file checks, registration and private offline catalog',flush=True)

    run([*ps,BASE/'tools/check-preview-launch.ps1','-Preview',first],env)
    print('PASS all eight shortcuts, native independent text app opened via the guide route and closed',flush=True)
    profile=first/'profile'
    local=dict(env,LOCALAPPDATA=str(profile))
    host=first/'HaiyuePet.exe'
    def command(plugin,text):
        result=run([host,'--extension-test',plugin,text],local,timeout=28)
        assert result.startswith('PASS '+plugin+' active=false')
        return result
    assert '还没有项目授权' in command('tools','项目授权')
    assert 'whale/fixture' in command('tools','当前范围')
    assert '已生成' in command('tools','周报 离线验收 | 一 | 二 | 三')
    assert '已生成' in command('tools','待办表 示例 | - [ ] 核对工具')
    output=profile/'HaiyuePet/tools/output'
    for ext,part,text in [('docx','word/document.xml','离线验收'),('xlsx','xl/worksheets/sheet1.xml','核对工具')]:
        file,=output.rglob('*.'+ext)
        with ZipFile(file) as archive:
            assert text.encode() in archive.read(part)
    assert not any((second/'profile/HaiyuePet/tools/output').rglob('*.*'))
    assert '已采用' in command('play','自迭代游戏 潮汐救援')
    mgr=first/'play/tools/adapters.ps1'
    for slug in GAMES:
        for action in ['Uninstall','Install']:
            assert action in run([*ps,mgr,action,slug],local)
    assert '学习已关闭' in command('play','学习报告 潮汐救援')
    assert not (scratch/'HaiyuePet').exists()
    print('PASS offline native host, Office readback, empty grants, self-iteration and reinstall of three games',flush=True)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Tests require assertions')
    with tempfile.TemporaryDirectory(prefix='servant-p08-') as temp:
        exercise(Path(temp))
