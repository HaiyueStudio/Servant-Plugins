"""Only disposable project profiles and local, synthetic MCP peers."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from zipfile import ZipFile

import inbox
import pairing as p
from tool_api import BASE, fixture
from mail_copy import session, WHALE, MAPLE, BODY

OLD='4176344452176c2231f8d9bcce3e993e8ee0eb91e9466caa4212dcdd3d25e9e6'


def current(name='studio'):
    row,=[r for r in p.control('list')['grants'] if r['scope']==WHALE and r['name']==name]
    return row


def ref(row):
    return {k:row[k] for k in ('id','scope','name','revision')}


def snapshot(row):
    return dict(ref(row), **{k:row[k] for k in ('mode','bound','expires')})


def test_bound():
    uri='file:///D:/Fixtures/Studio'
    p.control('approve',mode='in',seconds=900,root=uri,**p.request(WHALE,'pin'))
    row=current('pin')
    assert row['bound']
    cfg=p.profile(row)
    def start(peer):
        peer.serial+=1
        peer.p.stdin.write(json.dumps(dict(jsonrpc='2.0',id=peer.serial,method='tools/call',
            params=dict(name='servant_send',arguments=dict(text='pending fixture')))).encode()+b'\n')
        peer.p.stdin.flush()
        challenge=json.loads(peer.p.stdout.readline())
        assert challenge['method']=='roots/list'
        return challenge['id']
    def finish(peer,challenge,location,deny):
        peer.p.stdin.write(json.dumps(dict(jsonrpc='2.0',id=challenge,
            result=dict(roots=[dict(uri=location)]))).encode()+b'\n')
        peer.p.stdin.flush()
        response=json.loads(peer.p.stdout.readline())
        assert response['id']==peer.serial and ('error' in response)==deny
    peer=p.connect_with_roots(cfg)
    challenge=start(peer)
    p.control('pause',**snapshot(row))
    p.control('resume',**snapshot(current('pin')))
    finish(peer,challenge,uri,True)
    assert current('pin')['inbox']==0
    fresh=p.connect_with_roots(cfg)
    finish(fresh,start(fresh),uri+'-wrong',True)
    finish(fresh,start(fresh),uri,False)
    assert current('pin')['inbox']==1
    p.control('pause',**snapshot(current('pin')))
    p.control('revoke',**ref(current('pin')))
    assert not any(x['name']=='pin' for x in p.control('list')['grants'])
    print('PASS in-flight roots reply invalidated, fresh connection root check, revoke while paused')


def test_open_previews(root,fx,exe):
    app=exe.with_name('ServantProjects.exe')
    row=p.approve(WHALE,'studio','both')
    original=p.profile(row)
    p.control('config',True,**dict(ref(row),scope=MAPLE))
    with subprocess.Popen([fx,app,'external'],stdout=subprocess.PIPE,encoding='utf-8') as form:
        try:
            assert form.stdout.readline().strip()=='PREVIEW_READY'
            p.control('pause',**snapshot(row))
            p.control('resume',**snapshot(current()))
            assert form.wait(timeout=12)==0
        finally:
            if form.poll() is None:
                form.kill()
    assert current()['revision']==2
    if '--sdk' in sys.argv:
        p.roundtrip(original)
        p.probe('项目消息 studio','MCP synthetic reply')
        print('PASS SDK client and native host exchanged synthetic messages after resume')
    test=p.approve(WHALE,'ui-test','in')
    cfg=p.profile(test)
    p.control('pause',**snapshot(test))
    p.control('resume',**snapshot(current('ui-test')))
    fresh=p.connect(cfg)
    num=fresh.tool('servant_send',text=BODY)['queued']
    copy,_=fixture(root,'MailCopy')
    args=[copy,app,str(test['id']),str(test['expires']),str(num)]
    with subprocess.Popen([*args,'','revoke','2'],stdout=subprocess.PIPE,encoding='utf-8') as form:
        try:
            assert form.stdout.readline().strip()=='READY_FOR_REVOCATION'
            p.control('pause',**snapshot(current('ui-test')))
            p.control('resume',**snapshot(current('ui-test')))
            stdout,_=form.communicate(timeout=16)
            assert form.returncode==0 and stdout.startswith('PASS') and not list(root.rglob('*.docx'))
        finally:
            if form.poll() is None:
                form.kill()
    subprocess.run([*args,root/'copies.png','save','4'],check=True,timeout=28)
    assert len(list(root.rglob('*.docx')))==len(list(root.rglob('*.xlsx')))==1
    assert p.connect(cfg).tool('servant_status',id=num)['state']=='taken'
    print('PASS external pause/resume hides both open previews, new review saves both formats')


def run(root):
    os.environ.update(LOCALAPPDATA=str(root),WEBVIEW2_USER_DATA_FOLDER=str(root/'webview'))
    p.work=root
    exe=root/'tools/dist/servant-tools.exe'
    inbox.broker=p.broker=exe
    p.host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',p.host)
    dist=BASE.parents[1]/'dist'
    pkg,=[x for x in json.loads((dist/'catalog.json').read_bytes())['plugins'] if x['id']=='tools']
    def extract(archive,expected,where):
        assert hashlib.sha256(archive.read_bytes()).hexdigest()==expected.lower()
        with ZipFile(archive) as z:
            z.extractall(where)
    extract(dist/pkg['file'],pkg['sha256'],root)
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'],check=True,timeout=20)
    fx,_=fixture(root,'Pause')
    def click(action,*files):
        subprocess.run([fx,exe.with_name('ServantProjects.exe'),action,*files],check=True,timeout=18)

    if '--upgrade' in sys.argv:
        extract(dist/'tools-0.21.0.zip',OLD,root/'old')
        p.broker=root/'old/tools/dist/servant-tools.exe'
    previous=p.pet=session(p.broker)
    initial=p.approve(WHALE,'studio','both')
    legacy=p.connect(p.profile(initial))
    mid=legacy.tool('servant_send',text='synthetic incoming')['queued']
    assert '等待对端读取' in previous.command('发送项目 studio | synthetic outgoing')['notice']
    p.broker=exe
    p.pet=session(exe)
    row=current()
    assert row['revision']==0 and not row['paused'] and row['paired']
    assert row['expires']==initial['expires'] and row['inbox']==row['outbox']==1
    cfg=p.profile(row)
    peer=p.connect(cfg)
    p.diagnostic(peer,True,True)
    other=p.connect(p.profile(p.approve(MAPLE,'studio','in')))
    watcher=session(exe)
    assert '开始监听' in watcher.command('监听项目 studio')['notice']
    draft=session(exe)
    pending,=re.findall(r'/tools (确认发件 studio \| [A-F0-9]{12})',draft.command('拟发项目 studio | draft')['notice'])
    copy=session(exe)
    save,=re.findall(r'/tools (保存来信 studio \| [A-F0-9]{12})',copy.command(f'来信文档 studio | #{mid}')['notice'])
    with inbox.listener() as bg:
        assert bg.rpc(inbox.RPC,op='subscribe',scope=WHALE,projects=['studio'])['items']
        click('cancel')
        assert snapshot(current())==snapshot(row)
        click('pause',BASE/'target/paused.png')
        paused=current()
        assert paused['paused'] and snapshot(paused)==dict(snapshot(row),revision=1)
        p.probe('项目授权','已暂停')
        for op in ['history','preview','config','diagnostics','post']:
            p.control(op,True,**ref(paused))
        for c in (peer,legacy):
            c.tool('servant_send',True,text='blocked')
            c.tool('servant_next',True)
        for client in (previous,p.pet):
            for text in ('发送项目 studio | blocked','项目消息 studio'):
                assert client.command(text)['notice'].startswith('工具未执行')
        closed=subprocess.run([cfg['command'],*cfg['args']],input=b'',capture_output=True,timeout=8)
        assert closed.returncode!=0
        other.tool('servant_send',text='maple-only')
        assert 'maple-only' in p.pet.command('项目消息 studio',MAPLE)['notice']
        click('resume')
        restored=current()
        assert not restored['paused'] and snapshot(restored)==dict(snapshot(row),revision=2)
        assert not restored['contacted'] and not p.control('diagnostics',**ref(restored))['check']
        assert next(iter(p.control('config',**ref(restored))['config']['mcpServers'].values()))==cfg
        for op in ['history','config','revoke']:
            p.control(op,True,**ref(row))
        for c in (peer,legacy):
            c.tool('servant_next',True)
            c.tool('servant_send',True,text='stale')
        assert draft.command(pending)['notice'].startswith('工具未执行')
        assert copy.command(save)['notice'].startswith('工具未执行')
        assert not list(root.rglob('*.docx'))
        assert bg.rpc(inbox.RPC,op='poll',scope=WHALE)=={'items':[]}
        time.sleep(2.1)
        assert '监听已停止' in watcher.command()['notice']
    fresh=p.connect(cfg)
    assert fresh.tool('servant_status',id=mid)['state']=='taken'
    msg=fresh.tool('servant_next')['message']
    assert msg['body']=='synthetic outgoing'
    fresh.tool('servant_ack',id=msg['id'])
    assert fresh.tool('servant_next')['message'] is None
    assert 'synthetic incoming' in p.pet.command('项目消息 studio')['notice']
    if '--upgrade' in sys.argv:
        print('PASS 0.21.0 live peers and pending two-way queue through upgrade')
    print('PASS UI cancel, pause and resume, actor isolation, two watchers, stale MCP, draft and copy, receipts')
    def compete(_):
        result=subprocess.run([exe,'--project-manage'],input=json.dumps(dict(op='pause',**snapshot(restored))).encode(),
                              stdout=subprocess.PIPE,check=True,timeout=10)
        return json.loads(result.stdout)['ok']
    with ThreadPoolExecutor(max_workers=2) as pool:
        assert sum(pool.map(compete,range(2)))==1
    last=current()
    assert last['paused'] and last['revision']==3
    with closing(sqlite3.connect(root/'HaiyuePet/tools/mailboxes.sqlite3')) as db:
        db.execute('UPDATE grants SET expires=0 WHERE id=?',(last['id'],))
        db.commit()
        p.control('resume',True,**snapshot(last))
        assert not any(x['id']==last['id'] for x in p.control('list')['grants'])
        assert not db.execute('SELECT 1 FROM grant_revisions WHERE owner=?',(last['id'],)).fetchall()
    print('PASS concurrent pause, expiry while suspended, cascading revision cleanup')
    test_bound()
    test_open_previews(root,fx,exe)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with tempfile.TemporaryDirectory(prefix='servant-pause-') as temp:
        try:
            run(Path(temp))
        finally:
            for client in p.peers:
                if not client.p.stdin.closed:
                    client.close()
