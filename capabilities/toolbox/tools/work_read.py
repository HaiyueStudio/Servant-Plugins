"""Read-only integration test. A designated synthetic local thread is required.
No queue submission, cloud chat enumeration, or changes to the desktop account.
"""
import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from zipfile import ZipFile

import pairing as p
from tool_api import BASE, fixture
from mail_copy import session
from pause import current, ref, snapshot


def exercise(root, test):
    os.environ.update(LOCALAPPDATA=str(root),WEBVIEW2_USER_DATA_FOLDER=str(root/'webview'))
    p.work=root
    p.broker=root/'tools/dist/servant-tools.exe'
    p.host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',p.host)
    dist=BASE.parents[1]/'dist'
    entry,=[r for r in json.loads((dist/'catalog.json').read_bytes())['plugins'] if r['id']=='tools']
    archive=dist/entry['file']
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==entry['sha256'].lower()
    with ZipFile(archive) as package:
        package.extractall(root)
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'],check=True,timeout=20)
    p.pet=session(p.broker)
    name='live-work'
    p.request(p.scope,name)
    fx,_=fixture(root,'Work')
    extra=[str(test.picture)] if test.picture else []
    subprocess.run([fx,p.broker.with_name('ServantProjects.exe'),test.directory,test.thread,*extra],
                   timeout=90,check=True)
    row=current(name)
    assert row['work'] and row['bound'] and row['mode']=='in' and row['inbox']==1
    p.control('config',True,**ref(row))
    p.probe('项目消息 '+name,test.expected)
    p.probe('发送项目 '+name+' | blocked','未授权此方向')
    print('PASS approved synthetic thread, native project dialog, cancel, explicit latest, only one incoming reply')
    p.control('pause',**snapshot(row))
    p.control('resume',**snapshot(current(name)))
    restored=current(name)
    assert restored['revision']==2 and restored['inbox']==1
    with subprocess.Popen([p.broker,'--work-link'],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as link:
        def call(op,**kw):
            link.stdin.write(json.dumps(dict(op=op,**kw)).encode()+b'\n')
            link.stdin.flush()
            return json.loads(link.stdout.readline())
        try:
            assert not call('open',confirm=True,**ref(row))['ok']
            assert call('open',confirm=True,latest=True,**ref(restored))['ok']
            assert call('poll')['data']['received']==0
            assert not call('preview')['ok']
            p.control('revoke',**ref(restored))
            assert not call('poll')['ok']
            assert not p.control('list')['grants']
        finally:
            link.stdin.close()
            try:
                link.wait(timeout=8)
            except subprocess.TimeoutExpired:
                link.kill()
    print('PASS MCP export denied, native read, no write grant, pause, stale session, replay and revoke')


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ('directory','thread','expected'):
        parser.add_argument('--'+key,required=True)
    parser.add_argument('--picture',type=Path)
    test=parser.parse_args()
    assert re.fullmatch(r'[0-9a-fA-F-]{36}',test.thread) and test.expected
    with tempfile.TemporaryDirectory(prefix='servant-work-qa-') as tmp:
        try:
            exercise(Path(tmp),test)
        finally:
            for client in p.peers:
                client.close()
