"""Run only synthetic local documents and test forms. Never launch Explorer."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from tool_api import BASE, connect, invoke, start, finish, artifact, fixture, key

OWNER='whale/fixture'
OLD='120bff8b6c2f64e80990d62550e07ef298c59e4504fa02d73ac2678dddc48ac0'
OPS=['office.recent','office.locate','office.handoff','office.revokehandoff']


def exercise(root):
    os.environ.update(LOCALAPPDATA=str(root),WEBVIEW2_USER_DATA_FOLDER=str(root/'webview'))
    dist=BASE.parents[1]/'dist'
    pkg,=[row for row in json.loads((dist/'catalog.json').read_bytes())['plugins'] if row['id']=='tools']
    archive=dist/pkg['file']
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==pkg['sha256'].lower()
    with ZipFile(archive) as z:
        z.extractall(root)
    host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',host)
    register=root/'tools/tools/register.ps1'
    subprocess.run(['pwsh','-NoProfile','-File',register,'Install'],check=True)
    fx,_=fixture(root,'Output')
    office=root/'tools/dist/ServantOffice.exe'
    window=office.with_name('ServantWindow.exe')
    profile=root/'HaiyuePet/tools'
    output=profile/'output'/key(OWNER)
    def cli(text):
        return subprocess.check_output([host,'--extension-test','tools',text],stderr=subprocess.STDOUT,encoding='utf-8',timeout=15)
    def redeem(token):
        return subprocess.check_output([fx,office,'redeem'],input=token.encode()+b'\n',timeout=8)
    def recent(scope=OWNER,fmt='all',page=1):
        with connect(root,OPS,scope) as api:
            return invoke(api,'office.recent',format=fmt,page=page)
    def denied(api,op,**kwargs):
        result=finish(api,start(api,op,**kwargs))
        assert not result['ok'] and 'path' not in result and 'data' not in result, result
    def create(actor):
        with connect(root,['office.document'],actor) as api:
            return artifact(root,invoke(api,'office.document',title='SYNTHETIC_MARKER',body='测试内容'),actor)
    if '--upgrade' in sys.argv:
        old=dist/'tools-0.13.0.zip'
        assert hashlib.sha256(old.read_bytes()).hexdigest()==OLD
        with ZipFile(old) as z:
            z.extractall(root/'legacy')
        with connect(root/'legacy',['office.document'],OWNER) as api:
            previous=artifact(root,invoke(api,'office.document',title='旧成果',body='保留文件'),OWNER)
        assert previous.exists() and recent()['total']==0
    doc=create(OWNER)
    assert '已生成' in cli('表格 合成 | 名称,次数;鲸,1')
    listing=recent()
    assert listing['total']==2 and [r['format'] for r in listing['items']]==['xlsx','docx']
    assert 'SYNTHETIC' not in str(listing) and 'path' not in str(listing)
    ident=listing['items'][1]['id']
    assert re.fullmatch('[0-9a-f]{10}',ident) and ident==doc.stem[-10:]
    assert ident in cli('最近成果 文档') and ident not in cli('最近成果 表格')
    assert str(doc) in cli('核对成果 '+ident.upper()).replace('\\\\','\\')
    token=re.search(r'[0-9A-F]{32}',cli('交给桌面 '+ident))[0]
    assert not any(s in cli('最近成果') for s in [token,'SYNTHETIC'])
    for other in ['maple/fixture','whale/different']:
        with connect(root,OPS,other) as api:
            assert invoke(api,'office.recent',format='all')['items']==[]
            for op in OPS[1:]:
                denied(api,op,id=ident)
    with connect(root) as api:
        assert api('open',scope='desktop',allow=OPS)['error']['code']=='invalid_grant'
    with connect(root,['office.recent'],OWNER) as api:
        assert api('call',tool='office.locate',input={'id':ident})['error']['code']=='forbidden'
        for args in [dict(format='all',page=9),dict(format='all',page=0),dict(format='exe'),dict(format='all',path=str(doc))]:
            assert not api('call',tool='office.recent',input=args)['ok']
    print('PASS native commands, no title or path in list, scoped filters and closed schemas',flush=True)

    subprocess.run([fx,office,'bulk','2','desktop'],timeout=15,check=True)
    with connect(root,OPS,OWNER) as api:
        assert api('call',tool='office.locate',input=dict(id='../a.docx'))['error']['code']=='invalid_input'
        data=invoke(api,'office.locate',id=ident)
        assert artifact(root,data,OWNER)==doc
        assert data['sha256'].lower()==hashlib.sha256(doc.read_bytes()).hexdigest()
        def offer():
            value=invoke(api,'office.handoff',id=ident)
            assert value['ttlSeconds']==120 and 'path' not in value
            return value['ticket']
        for app in (office,window):
            image=BASE/'target'/('recent-'+app.stem+'.png')
            image.parent.mkdir(parents=True,exist_ok=True)
            subprocess.run([fx,app,'ui',doc,image],input=(token+'\n').encode(),check=True,timeout=15)
            assert redeem(token)==b'denied' and image.stat().st_size>3000
            token=offer()
        with ThreadPoolExecutor(max_workers=2) as pool:
            assert sorted(pool.map(redeem,[token]*2))==[b'denied',b'ok']
        current=offer()
        stale=subprocess.check_output([fx,office,'expire',ident,data['sha256']],timeout=6).decode().strip()
        assert redeem(stale)==b'denied' and redeem(current)==b'ok'
        token=offer()
        folder=profile/'once/outputs'
        retained=(folder/(token+'.once')).read_bytes()
        shutil.copyfile(folder/(token+'.once'),folder/('B'*32+'.once'))
        assert redeem('B'*32)==b'denied' and redeem(token)==b'ok'
        (folder/(token+'.once')).write_bytes(retained)
        assert redeem(token)==b'denied'
        replaced=offer()
        active=offer()
        assert redeem(replaced)==b'denied'
        assert not invoke(api,'office.revokehandoff',id=ident)['active']
        assert redeem(active)==b'denied'
        print('PASS pending revocation, replacement, replay under original name and active revocation',flush=True)
        print('PASS packaged Office and Window forms, no clipboard or shell, one-file transfer, expiry, replay and race',flush=True)

        token=offer()
        original=doc.read_bytes()
        doc.write_bytes(b'!'+original[1:])
        denied(api,'office.locate',id=ident)
        denied(api,'office.handoff',id=ident)
        assert redeem(token)==b'denied'
        doc.unlink()
        denied(api,'office.locate',id=ident)
        doc.write_bytes(original)
        alias=root/'same-file.bin'
        os.link(doc,alias)
        denied(api,'office.locate',id=ident)
        alias.unlink()
        assert invoke(api,'office.locate',id=ident)['path']==str(doc)
    forged=output/'20270101-000000-abcdef0000.docx'
    forged.write_bytes(original)
    assert recent()==listing
    index=profile/'recent'/(key(OWNER)+'.bin')
    before=index.read_bytes()
    assert b'SYNTHETIC' not in before and doc.name.encode() not in before
    index.write_bytes(b'broken')
    with connect(root,OPS,OWNER) as api:
        denied(api,'office.recent',format='all')
    with connect(root,['office.document'],OWNER) as api:
        saved=finish(api,start(api,'office.document',title='测试索引故障',body='合成'))
        assert saved['ok'] and '未能登记' in saved['message']
        assert artifact(root,saved['data'],OWNER).is_file() and index.read_bytes()==b'broken'
    index.write_bytes(before)
    neighbor='maple/copied'
    transplanted=index.with_name(key(neighbor)+'.bin')
    transplanted.write_bytes(before)
    with connect(root,OPS,neighbor) as api:
        denied(api,'office.recent',format='all')
    # Only use a junction that points to this fixture's own output directory.
    junction=output.with_name(key('maple/junction'))
    subprocess.run(['pwsh','-NoProfile','-Command',
        "$ErrorActionPreference='Stop';New-Item -ItemType Junction -Path $env:QA_LINK -Target $env:QA_DIR|Out-Null"],
        env=dict(os.environ,QA_LINK=str(junction),QA_DIR=str(output)),check=True,timeout=10)
    try:
        assert junction.is_junction()
        prior=set(output.iterdir())
        with connect(root,['office.document'],'maple/junction') as api:
            denied(api,'office.document',title='ignored',body='test')
        assert prior==set(output.iterdir())
    finally:
        if junction.is_junction():
            junction.rmdir()
    print('PASS saved unindexed output on damaged history without replacing damaged index',flush=True)
    print('PASS deletion, unchanged-length tamper, hard link, junction, unindexed file and protected scope index',flush=True)
    if '--upgrade' in sys.argv:
        with connect(root/'legacy',['office.document'],OWNER) as legacy:
            old_file=artifact(root,invoke(legacy,'office.document',title='回退',body='旧版'),OWNER)
        assert previous.exists() and old_file.exists() and recent()==listing
        print('PASS original 0.13.0 outputs preserved and unindexed, newer records survived rollback',flush=True)
    parallel='maple/batch'
    with ThreadPoolExecutor(max_workers=4) as pool:
        docs=list(pool.map(create,[parallel]*8))
    assert {row['id'] for row in recent(parallel)['items']}=={p.stem[-10:] for p in docs}
    subprocess.run([fx,office,'bulk','58',parallel],check=True,timeout=35)
    page=recent(parallel,page=8)
    assert page['total']==64 and page['pages']==8 and len(page['items'])==8
    assert all(p.exists() for p in docs)
    assert len(list(docs[0].parent.glob('*.docx')))==66
    assert len(set(row['id'] for row in page['items'])&{p.stem[-10:] for p in docs})==6
    subprocess.run(['pwsh','-NoProfile','-File',register,'Uninstall'],check=True)
    print('PASS concurrent writers and 64-entry retention, paging, no document deletion',flush=True)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with TemporaryDirectory(prefix='servant-output-') as temp:
        exercise(Path(temp))
