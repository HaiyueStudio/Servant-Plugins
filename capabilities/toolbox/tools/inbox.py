"""Packaged, disposable inbox, synthetic MCP peers and live game controllers only."""
from contextlib import closing, contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
from threading import Timer
from zipfile import ZipFile

from pairing import Rpc

BASE=Path(__file__).resolve().parents[1]
DIST=BASE.parents[1]/'dist'
CATALOG=DIST/'catalog.json'
OWNER='whale/fixture'
OTHER='maple/fixture'
RPC='desktop.inbox'

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def grant(scope,name,mode='in'):
    return subprocess.check_output([broker,'--grant-project',scope,name,mode],timeout=10,encoding='ascii').strip()

def revoke(scope,name):
    subprocess.run([broker,'--revoke-project',scope,name],timeout=10,check=True,stdout=subprocess.DEVNULL)

@contextmanager
def peer(secret):
    with closing(Rpc(broker,['--project-mcp'],{**os.environ,'SERVANT_PROJECT_KEY':secret})) as sender:
        sender.rpc('initialize',protocolVersion='2025-06-18')
        yield sender

@contextmanager
def listener():
    with closing(Rpc(broker,['--stdio','--inbox'])) as client:
        initialized=client.rpc('initialize',instance='fixture',protocol=1,mode='live',
                               grants=['inbox.counts','actor.scope'])
        assert initialized['services']==['desktop.inbox/v1']
        yield client

def cases():
    first=grant(OWNER,'first')
    second=grant(OWNER,'second','both')
    grant(OWNER,'out','out')
    grant(OTHER,'first')
    def subscribe(c,names,deny=False):
        return c.rpc(RPC,deny,op='subscribe',scope=OWNER,projects=names)
    def poll(c):
        return c.rpc(RPC,op='poll',scope=OWNER)
    with closing(Rpc(broker,['--stdio','--inbox'])) as client:
        client.rpc('initialize',True,instance='fixture',protocol=1,mode='live',
                   grants=['presentation.suggest','command.explicit','actor.scope'])
    for names in (['first','out'],['first','invalid'],['first','first'],[],['first | data']):
        with listener() as c:
            subscribe(c,names,True)
            c.rpc(RPC,True,op='poll',scope=OWNER)
    for payload in (dict(op='poll',scope=OTHER),dict(op='command',scope=OWNER,text='发送项目 second | PRIVATE_INBOX'),
                    dict(op='poll',scope=OWNER,text='工具目录')):
        with listener() as c:
            subscribe(c,['first'])
            c.rpc(RPC,True,**payload)
            c.rpc(RPC,True,op='poll',scope=OWNER)
    with listener() as c:
        c.rpc('desktop.request',True,op='command',scope=OWNER,text='文档 blocked | no file')
        c.rpc(RPC,True,op='subscribe',scope=OTHER,projects=['second'])
    assert not (root/'HaiyuePet/tools/output').exists()
    print('PASS inbox handshake, strict allowlist, atomic denial, direction, scope and command isolation')
    path=root/'HaiyuePet/tools/mailboxes.sqlite3'
    with peer(first) as p, peer(second) as q, listener() as c:
        with listener() as empty:
            initial=subscribe(empty,['first','second'])
            assert all(item['waiting']==item['latest']==0 for item in initial['items'])
            assert p.tool('servant_probe')['check']!=q.tool('servant_probe')['check']
            assert poll(empty)==initial
        print('PASS checking two connected mailboxes produces no inbox notification')
        alpha=p.tool('servant_send',text='PRIVATE_INBOX alpha')['queued']
        beta=q.tool('servant_send',text='PRIVATE_INBOX beta')['queued']
        with closing(sqlite3.connect(path)) as db:
            db.execute('BEGIN EXCLUSIVE')
            assert subscribe(c,['first','second'])=={'busy':True}
            db.rollback()
        before=digest(path)
        counts=subscribe(c,['first','second'])
        assert counts=={'items':[dict(project='first',waiting=1,latest=alpha),
                                  dict(project='second',waiting=1,latest=beta)]}
        assert poll(c)==counts and digest(path)==before
        assert p.tool('servant_probe')['ok'] and poll(c)==counts
        assert p.tool('servant_status',id=alpha)['state']=='waiting'
        assert q.tool('servant_status',id=beta)['state']=='waiting'
        assert q.tool('servant_next')['message'] is None
        revoke(OWNER,'first')
        replacement=grant(OWNER,'first')
        with peer(replacement) as r:
            r.tool('servant_send',text='PRIVATE_INBOX new owner')
            assert poll(c)['items']==counts['items'][1:]
            with closing(sqlite3.connect(path)) as db:
                db.execute("UPDATE grants SET expires=0 WHERE project='second' AND scope=?",(OWNER,))
                db.commit()
            assert poll(c)=={'items':[]}
            assert poll(c)=={'items':[]}
    print('PASS lock retry, read-only database, pending state, partial revoke, expiry and same-name replacement')

def game(role, title):
    scope=role+'/fixture'
    key=grant(scope,'game-fixture')
    with peer(key) as p:
        proc=subprocess.Popen([host,'--extension-test','play','陪我玩'+title,'--with-inbox',role],
                              stdout=subprocess.PIPE,stderr=subprocess.PIPE,encoding='utf-8')
        timer=Timer(27,proc.kill)
        timer.start()
        phase=0
        try:
            for line in proc.stdout:
                if line.strip()=='DELIVER':
                    assert phase==0
                    assert p.tool('servant_probe')['ok']
                    number=p.tool('servant_send',text='PRIVATE_INBOX /tools 文档 DO_NOT_RUN | test')['queued']
                    phase=1
                elif line.strip()=='REVOKE':
                    assert phase==1 and p.tool('servant_status',id=number)['state']=='waiting'
                    revoke(scope,'game-fixture')
                    p.tool('servant_probe',True)
                    grant(scope,'game-fixture')
                    phase=2
                elif line.startswith('PASS '+role+' simultaneous game'):
                    assert phase==2
                    print(title,line.strip(),flush=True)
                    phase=3
            assert proc.wait(4)==0 and phase==3,(phase,proc.stderr.read()[-450:])
        finally:
            timer.cancel()
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            proc.stdout.close()
            proc.stderr.close()
            revoke(scope,'game-fixture')

def install():
    (root/'fixture-only').touch()
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',host)
    packages=json.loads(CATALOG.read_text('utf-8'))['plugins']
    for name in ('tools','play'):
        row=next(p for p in packages if p['id']==name)
        file=DIST/row['file']
        assert digest(file)==row['sha256'].lower()
        with ZipFile(file) as z:
            z.extractall(root)
        script(name,'register','Install')
    script('play','adapters','Connect','-Catalog',CATALOG,'-Sha256',digest(CATALOG))
    for slug in ('whale-maker','dafeiyu'):
        script('play','adapters','Install',slug)

def script(name,tool,*args):
    subprocess.run(['pwsh','-NoProfile','-File',root/name/'tools'/(tool+'.ps1'),*args],
                   timeout=35,check=True)

if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Requires assertions')
    with tempfile.TemporaryDirectory(prefix='servant-inbox-') as tmp:
        root=Path(tmp)
        host=root/'HaiyuePet.exe'
        broker=root/'tools/dist/servant-tools.exe'
        os.environ.update(LOCALAPPDATA=tmp,WEBVIEW2_USER_DATA_FOLDER=tmp+'/webview')
        install()
        cases()
        game('whale','鲸屿制造')
        game('maple','大肥鱼')
        for slug in ('whale-maker','dafeiyu'):
            script('play','adapters','Uninstall',slug)
        for name in ('tools','play'):
            script(name,'register','Uninstall')
