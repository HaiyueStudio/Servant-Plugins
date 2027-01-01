"""End-to-end local ZIP tests using only test-owned files and test windows."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from tool_api import BASE, artifact, connect, finish, fixture, invoke, key, start

WHALE='whale/fixture'
MAPLE='maple/fixture'
BUNDLE='office.bundle'
OPS=[BUNDLE,'office.recent','office.locate','office.handoff','office.revokehandoff']
OLD='52bf6114a225d2699540a92d11f3296b41e695b4c028c689505352db1c71dbec'


def check_archive(path,ordered):
    with ZipFile(path) as z:
        names=[f'{index:02}-{src.stem[-10:]}{src.suffix}' for index,src in enumerate(ordered,1)]
        assert z.namelist()==names and z.testzip() is None
        for src,name in zip(ordered,names,strict=True):
            assert z.read(name)==src.read_bytes()
        assert not z.comment


def main(root):
    os.environ.update(LOCALAPPDATA=str(root),WEBVIEW2_USER_DATA_FOLDER=str(root/'webview'))
    dist=BASE.parents[1]/'dist'
    pkg,=[row for row in json.loads((dist/'catalog.json').read_bytes())['plugins'] if row['id']=='tools']
    archive=dist/pkg['file']
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==pkg['sha256'].lower()
    with ZipFile(archive) as z:
        z.extractall(root)
    source=root
    if '--upgrade' in sys.argv:
        old=dist/'tools-0.20.0.zip'
        assert hashlib.sha256(old.read_bytes()).hexdigest()==OLD
        source=root/'legacy'
        with ZipFile(old) as z:
            z.extractall(source)
    host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',host)
    register=root/'tools/tools/register.ps1'
    subprocess.run(['pwsh','-NoProfile','-File',register,'Install'],check=True,timeout=20)
    ui,_=fixture(root,'Bundle')
    fx,_=fixture(root,'Output')
    targetfx,_=fixture(root,'Guide')
    office=root/'tools/dist/ServantOffice.exe'
    window=office.with_name('ServantWindow.exe')
    home=root/'HaiyuePet/tools'
    output=home/'output'
    owner=output/key(WHALE)
    qa=BASE/'target'
    qa.mkdir(exist_ok=True)

    def native(text):
        return subprocess.check_output([host,'--extension-test','tools',text],encoding='utf-8',timeout=20)
    def redeem(ticket):
        return subprocess.check_output([fx,office,'redeem'],input=ticket.encode()+b'\n',timeout=8)
    def denied(api,ids):
        res=finish(api,start(api,BUNDLE,ids=ids))
        assert not res['ok'] and 'data' not in res and 'path' not in res, res
    def recent(api,fmt='all'):
        return invoke(api,'office.recent',format=fmt)
    def pair(scope):
        with connect(source,['office.document','office.budget'],scope) as api:
            return [artifact(root,invoke(api,name,title='SYNTHETIC_ONLY',body=body),scope)
                    for name,body in [('office.document','测试文档'),('office.budget','物品,数量,单价;画纸,5,8')]]
    def capture(mode,operation):
        with subprocess.Popen([targetfx,window,mode],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as target:
            try:
                target.stdin.write((WHALE+'\n').encode())
                target.stdin.flush()
                ticket=target.stdout.readline().decode().strip()
                assert re.fullmatch('[A-F0-9]{32}',ticket)
                with connect(root,[operation],WHALE) as api:
                    data=invoke(api,operation,ticket=ticket)
                    assert data['mask_count']==1
                    return artifact(root,data,WHALE)
            finally:
                target.stdin.close()
                assert target.wait(8)==0

    selected=pair(WHALE)
    other=pair(MAPLE)
    selected.extend([capture('capture','window.capture'),capture('movie','window.record')])
    ids=[path.stem[-10:] for path in selected]
    other_ids=[path.stem[-10:] for path in other]
    assert len(set(ids+other_ids))==6
    private=owner/'20270101-000001-0000000001.docx'
    private.write_bytes(b'never include unregistered files')
    with connect(root,OPS[1:],WHALE) as api:
        assert api('call',tool=BUNDLE,input={'ids':ids})['error']['code']=='forbidden'
    with connect(root,OPS,WHALE) as api:
        descriptor,=[row for row in api('list')['tools'] if row['id']==BUNDLE]
        schema=descriptor['inputSchema']
        assert schema['required']==['ids'] and not schema['additionalProperties'] and descriptor['effect']=='copy'
        assert descriptor['cancel']=='none' and not descriptor['oneUseTicket']
        assert schema['properties']['ids']['maxItems']==8
        for args in ({'ids':[]},{'ids':ids[:1]},{'ids':['aBcde12345','ABCDE12345']},
                     {'ids':[ids[0],str(private)]},{'ids':[','.join(ids),ids[0]]},{'ids':ids,'path':str(root)},
                     {'ids':ids,'scope':MAPLE},{'ids':ids*3},{'ids':[ids[0],'z'+ids[1]]}):
            assert not api('call',tool=BUNDLE,input=args)['ok']
        denied(api,[ids[0],other_ids[0]])
        denied(api,[ids[0],private.stem[-10:]])
        assert recent(api)['total']==4 and not list(owner.glob('*.zip'))
        backup=selected[1].read_bytes()
        try:
            selected[1].write_bytes(b'!'+backup[1:])
            denied(api,ids)
        finally:
            selected[1].write_bytes(backup)
        alias=root/'link.xlsx'
        os.link(selected[1],alias)
        try:
            denied(api,ids)
        finally:
            alias.unlink()
        assert not list(owner.glob('*.zip*'))
        before=home/'recent'/(key(WHALE)+'.bin')
        snapshot=before.read_bytes()
        data=invoke(api,BUNDLE,ids=[i.upper() for i in ids])
        package=artifact(root,data,WHALE)
        zid=data['id']
        assert zid=='z'+package.stem[-10:] and before.read_bytes()==snapshot
        assert [row['id'] for row in data['items']]==ids
        assert [row['sha256'].lower() for row in data['items']]==[hashlib.sha256(s.read_bytes()).hexdigest() for s in selected]
        check_archive(package,selected)
        rows=recent(api,'zip')
        assert rows['total']==1 and rows['items'][0]['id']==zid
        assert 'SYNTHETIC_ONLY' not in str(rows) and 'path' not in str(rows) and 'sha256' not in str(rows)
        assert recent(api)['total']==5 and recent(api,'avi')['total']==1
        located=invoke(api,'office.locate',id=zid.upper())
        assert artifact(root,located,WHALE)==package
        assert [i['id'] for i in located['items']]==ids
        assert [i['bytes'] for i in located['items']]==[s.stat().st_size for s in selected]
        assert located['sha256'].lower()==hashlib.sha256(package.read_bytes()).hexdigest()
        pending=invoke(api,'office.handoff',id=zid)['ticket']
        invoke(api,'office.revokehandoff',id=zid)
        assert redeem(pending)==b'denied'
        handoff=invoke(api,'office.handoff',id=zid)['ticket']
    for scope in [MAPLE,'whale/other']:
        with connect(root,OPS,scope) as api:
            denied(api,ids)
            assert recent(api,'zip')['total']==0
            for name in OPS[2:]:
                assert not finish(api,start(api,name,id=zid))['ok']
    print('PASS explicit selection, DOCX/XLSX, actual masked PNG/AVI, forged inputs, actor and project isolation',flush=True)
    if '--upgrade' in sys.argv:
        with connect(source,['office.recent','office.document'],WHALE) as api:
            assert recent(api)['total']==4
            extra=artifact(root,invoke(api,'office.document',title='回退',body='旧程序可继续写入'),WHALE)
        with connect(root,OPS,WHALE) as api:
            assert recent(api)['total']==6 and recent(api,'zip')==rows
            assert recent(api)['items'][0]['id']==extra.stem[-10:]
        print('PASS pinned 0.20.0 reads and writes, no ZIP in legacy index, new receipts survive rollback',flush=True)
    assert zid in native('最近成果 资料包')
    listing=native('核对成果 '+zid)
    assert '已核对 资料包' in listing and all(item in listing for item in ids)
    text=native('打包成果 '+ids[2]+'， '+ids[0])
    ident=re.search(r'已生成资料包 (z[0-9a-f]{10})',text)[1]
    check_archive(next(owner.glob('*'+ident[1:]+'.zip')),[selected[2],selected[0]])
    with connect(root,[BUNDLE],MAPLE) as api:
        maple=artifact(root,invoke(api,BUNDLE,ids=other_ids),MAPLE)
        check_archive(maple,other)
    print('PASS native host command and JSONL-only maple session',flush=True)
    subprocess.run([fx,office,'bulk','3','desktop'],timeout=10,check=True)
    desktop=output/key('desktop')
    originals={p.stem[-10:]:p for p in desktop.glob('*.docx')}
    oldest=min(originals.values(),key=lambda p:p.stat().st_mtime_ns)
    order=subprocess.check_output([ui,office,'ui',oldest,qa/'bundle.png'],input=handoff.encode()+b'\n',timeout=14).decode().strip().split(',')
    assert len(order)==2 and redeem(handoff)==b'denied'
    created,=desktop.glob('*.zip')
    check_archive(created,[originals[i] for i in order])
    print('PASS desktop selection, confirmation, cancel, tamper before commit, no nesting and one-use ZIP handoff',flush=True)

    def concurrent(_):
        with connect(root,[BUNDLE],WHALE) as api:
            return artifact(root,invoke(api,BUNDLE,ids=ids),WHALE)
    with ThreadPoolExecutor(max_workers=3) as pool:
        written=list(pool.map(concurrent,range(3)))
    assert len(set(written))==3
    for path in written:
        check_archive(path,selected)
    with connect(root,OPS,WHALE) as api:
        assert recent(api,'zip')['total']==5
        raw=package.read_bytes()
        package.write_bytes(raw[:-1]+b'!')
        assert not finish(api,start(api,'office.locate',id=zid))['ok']
        assert not finish(api,start(api,'office.handoff',id=zid))['ok']
        # Archive contents must survive removal of a source and must never
        # trigger a search for a similarly named file from another profile.
        selected[2].unlink()
        listing=invoke(api,'office.locate',id=ident)
        assert [i['id'] for i in listing['items']]==[ids[2],ids[0]]
        denied(api,ids)
    print('PASS simultaneous exports and modified ZIP rejected on locate and handoff',flush=True)
    # The additional index is encrypted and bound independently from the
    # legacy one. Never overwrite a corrupt index, or silently discard files.
    def packed_index(scope):
        return home/'recent'/(key('\0Servant.Bundle.1\0'+scope)+'.bin')
    index=packed_index(MAPLE)
    saved=index.read_bytes()
    assert maple.name.encode() not in saved
    try:
        index.write_bytes(packed_index(WHALE).read_bytes())
        with connect(root,OPS,MAPLE) as api:
            assert not finish(api,start(api,'office.recent',format='zip'))['ok']
            assert recent(api,'docx')['total']==1
            index.write_bytes(b'damaged')
            result=finish(api,start(api,BUNDLE,ids=other_ids))
            assert result['ok'] and '未能登记' in result['message'] and not result['data'].get('id')
            check_archive(artifact(root,result['data'],MAPLE),other)
            assert index.read_bytes()==b'damaged'
    finally:
        index.write_bytes(saved)
    with connect(root,OPS,MAPLE) as api:
        assert recent(api,'zip')['total']==1 and recent(api)['total']==3
    print('PASS transplanted or damaged ZIP index, originals readable, path retained on failed registration',flush=True)
    if '--limits' in sys.argv:
        subprocess.run([ui,office,'limit'],check=True,stdout=subprocess.PIPE,timeout=20)
        folder=output/key('whale/limit')
        paths=sorted(folder.glob('*.avi'),key=lambda f:f.stat().st_size)
        with connect(root,OPS,'whale/limit') as api:
            denied(api,[paths[0].stem[-10:],paths[2].stem[-10:]])
            assert recent(api,'zip')['total']==0
            value=finish(api,start(api,BUNDLE,ids=[s.stem[-10:] for s in paths[:2]]),timeout=24)
            assert value['ok'],value
            check_archive(artifact(root,value['data'],'whale/limit'),paths[:2])
        print('PASS synthetic 64 MiB boundary, 64 MiB plus one byte rejected',flush=True)
    subprocess.run(['pwsh','-NoProfile','-File',register,'Uninstall'],check=True,timeout=20)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with TemporaryDirectory(prefix='servant-bundle-') as work:
        main(Path(work))
