"""Inspect only registered outputs of a synthetic window in an isolated profile."""
import hashlib
import io
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from zipfile import ZipFile

from tool_api import BASE, artifact, connect, finish, fixture, invoke, key, start, wait_stream
from guides import MAPLE, WHALE
from PIL import Image, ImageChops, ImageStat
from docx import Document

OLD='fbfe622b5165183b44e72a9672bb0d1ad1b3f2e6ca2e6dd2d4a93b15d059aa69'


def decode(path,sample=False):
    # Independently parse the synthetic AVI's movi chunks without using idx1.
    data=path.read_bytes()
    at=data.index(b'movi')+4
    frames=[]
    count=0
    while data[at:at+4]==b'00dc':
        length,=struct.unpack_from('<I',data,at+4)
        count+=1
        if not sample or count in (1,60,121,230,340,450):
            frames.append(Image.open(io.BytesIO(data[at+8:at+8+length])).convert('RGB'))
        at+=8+length+(length%2)
    assert data[at:at+4]==b'idx1' and count==struct.unpack_from('<I',data,48)[0]
    return frames


def compare(path,frames,n):
    with Image.open(path) as frame:
        assert frame.size==(640,280) and frame.format=='PNG'
        assert all(b<8 for a,b in frame.convert('RGB').crop((26,98,182,164)).getextrema())
        def error(original):
            delta=ImageChops.difference(frame.convert('RGB'),original)
            return sum(ImageStat.Stat(delta).mean)/3
        scores=[error(image) for image in frames]
        assert scores[n-1]==min(scores) and scores[n-1]<2, scores
        assert max(scores)>3, 'test recording lacked motion'


def mutants(root,fx,app,path):
    folder=root/'samples'
    folder.mkdir()
    data=path.read_bytes()
    (folder/'valid.avi').write_bytes(data)
    marker=data.index(b'\xff\xc0',232)
    idx=data.rindex(b'idx1')
    for at in [0,4,8,16,32,48,64,76,116,128,140,168,192,216,220,224,228,232,marker+6,marker+8,idx,idx+4,idx+12,idx+16,idx+20]:
        copy=bytearray(data)
        copy[at]^=127
        (folder/f'bad-{at}.avi').write_bytes(copy)
    (folder/'short.avi').write_bytes(data[:120])
    (folder/'trailing.avi').write_bytes(data+b'extra')
    subprocess.run([fx,app,'parse',folder],check=True,timeout=15)


def run(root):
    os.environ.update(LOCALAPPDATA=str(root),WEBVIEW2_USER_DATA_FOLDER=str(root/'webview'))
    dist=BASE.parents[1]/'dist'
    pkg,=[item for item in json.loads((dist/'catalog.json').read_bytes())['plugins'] if item['id']=='tools']
    archive=dist/pkg['file']
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==pkg['sha256'].lower()
    with ZipFile(archive) as z:
        z.extractall(root)
    host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',host)
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'],check=True,timeout=15)
    fx,_=fixture(root,'Frame')
    targetfx,_=fixture(root,'Guide')
    app=root/'tools/dist/ServantWindow.exe'
    office=app.with_name('ServantOffice.exe')
    home=root/'HaiyuePet/tools'
    output=home/'output'
    qa=BASE/'target'
    qa.mkdir(exist_ok=True)

    def take(src,scope=WHALE,folder=root):
        with connect(folder,['office.handoff'],scope) as api:
            return invoke(api,'office.handoff',id=src.stem[-10:])['ticket']
    def editor(mode,number,*lines,photo=False):
        args=[fx,app,mode,str(number)]
        if photo:
            args.append(qa/'recorded-frame.png')
        return subprocess.check_output(args,input=''.join(str(t)+'\n' for t in lines),
                                       timeout=55 if mode=='limits' else 16,encoding='utf-8').strip()
    def issue(source,number,scope=WHALE,mode='issue',photo=False):
        value=editor(mode,number,take(source,scope),photo=photo)
        assert re.fullmatch('/tools 录屏取帧 [A-F0-9]{32}',value),value
        return value.split()[-1]
    def call(token,scope=WHALE):
        with connect(root,['window.frame'],scope) as api:
            value=finish(api,start(api,'window.frame',ticket=token))
            assert token not in str(value) and '.once' not in str(value)
            return value
    with subprocess.Popen([targetfx,app,'movie'],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as target:
        def record(scope,folder=root,stop=False,longest=False):
            target.stdin.write((('long:' if longest else '')+scope).encode()+b'\n')
            target.stdin.flush()
            code=target.stdout.readline().decode().strip()
            assert re.fullmatch('[A-F0-9]{32}',code)
            if scope=='desktop':
                payload=json.dumps(dict(v=1,op='record',scope=scope,arg=code)).encode()
                env={**os.environ,'SERVANT_RECORDER_PID':str(os.getpid())}
                data=json.loads(subprocess.check_output([app,'--tool'],env=env,input=payload,timeout=12))['data']
            else:
                with connect(folder,['window.record'],scope) as api:
                    job=start(api,'window.record',ticket=code)
                    if stop:
                        wait_stream(root)
                        result=api('cancel',job=job)
                        if result['state']!='finished':
                            result=finish(api,job)
                    else:
                        result=finish(api,job,timeout=38 if longest else 9)
                    assert result['ok'],result
                    data=result['data']
            assert data['mask_count']==1 and data['fps']==(15 if longest else 8) and data['stopped_early']==stop
            assert (1<data['frames']<16) if stop else data['frames']==(450 if longest else 16)
            return artifact(root,data,scope)
        try:
            direct=record('desktop')
            whale=record(WHALE)
            maple=record(MAPLE,stop=True)
            if '--limits' in sys.argv:
                longest=record(WHALE,longest=True)
            if '--upgrade' in sys.argv:
                legacy=root/'legacy'
                old=dist/'tools-0.19.0.zip'
                assert hashlib.sha256(old.read_bytes()).hexdigest()==OLD
                with ZipFile(old) as z:
                    z.extractall(legacy)
                previous=record(WHALE,legacy)
        finally:
            target.stdin.close()
            assert target.wait(6)==0
    print('PASS masked recording of animated isolated target, direct desktop, scoped whale and early-stop maple',flush=True)
    subprocess.run([fx,app,'launch'],check=True,timeout=10)
    assert subprocess.run([office,'--frames'],timeout=5).returncode==2
    desktop_frames=decode(direct)
    first=decode(whale)
    last=decode(maple)
    assert '第 16 帧' in editor('desktop',16)
    compare(next(direct.parent.glob('*.png')),desktop_frames,16)
    mutants(root,fx,app,direct)
    assert '已取消' in editor('cancel',3,take(whale))
    token=issue(whale,5,photo=True)
    pending=home/'once'/(token+'.once')
    backup=pending.read_bytes()
    summary=subprocess.check_output([host,'--extension-test','tools','录屏取帧 '+token],encoding='utf-8',timeout=14)
    assert '第 5 帧' in summary and token not in summary
    frame,=whale.parent.glob('*.png')
    compare(frame,first,5)
    pending.write_bytes(backup)
    assert not call(token)['ok'] and not pending.exists()
    print('PASS seek, pause, exact size, host PNG, independent motion and masking checks, restored ticket refused',flush=True)
    assert '录屏' in editor('reject',1,take(frame))
    token=issue(maple,len(last),MAPLE)
    result=call(token,MAPLE)
    assert result['ok'],result
    data=result['data']
    assert set(data)=={'width','height','bytes','format','path','frame','frames','fps'}
    assert data['frame']==data['frames']==len(last) and data['fps']==8
    compare(artifact(root,data,MAPLE),last,len(last))
    with connect(root,['window.frame'],WHALE) as api:
        entry,=api('list')['tools']
        assert entry['inputSchema']['required']==['ticket'] and entry['oneUseTicket'] and entry['effect']=='create'
        for extra in [dict(path=str(whale)),dict(frame=6),dict(scope=MAPLE)]:
            assert api('call',tool='window.frame',input=dict(ticket=token,**extra))['error']['code']=='invalid_request'
    with connect(root,['window.capture','window.record'],WHALE) as api:
        assert api('call',tool='window.frame',input=dict(ticket=token))['error']['code']=='forbidden'
    print('PASS final frame of early stop, minimal tool response, independent permission and strict ticket-only input',flush=True)

    # The new PNG is a normal indexed output. Only a new, separate grant
    # for that PNG, never the original movie, can enter the Office editor.
    def make_guide(stills):
        tokens=''.join(take(f)+'\n' for f in stills)
        request=subprocess.check_output([targetfx,office,'issue'],input=tokens,encoding='utf-8',timeout=14).strip()
        assert re.fullmatch('/tools 图文说明 [A-F0-9]{32}',request)
        with connect(root,['office.guide'],WHALE) as api:
            return artifact(root,invoke(api,'office.guide',ticket=request.split()[-1]),WHALE)
    before=set(output.rglob('*.png'))
    for mode in ['watch','confirmwatch']:
        with subprocess.Popen([fx,app,mode,'1'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf8') as watcher:
            try:
                watcher.stdin.write(take(whale)+'\n')
                watcher.stdin.flush()
                assert watcher.stdout.readline().strip()=='READY_FOR_REVOCATION'
                with connect(root,['office.revokehandoff'],WHALE) as api:
                    invoke(api,'office.revokehandoff',id=whale.stem[-10:])
                msg,_=watcher.communicate(timeout=10)
                assert watcher.returncode==0 and msg.startswith('PASS')
                print(msg.strip(),flush=True)
            finally:
                if watcher.poll() is None:
                    watcher.kill()
    for scope in [MAPLE,'whale/other']:
        token=issue(whale,4)
        assert not call(token,scope)['ok'] and not call(token)['ok']
    assert not call(issue(whale,3,mode='revoke'))['ok']
    pending=issue(whale,2)
    with connect(root,['office.revokehandoff'],WHALE) as api:
        invoke(api,'office.revokehandoff',id=whale.stem[-10:])
    assert not call(pending)['ok']
    pending=issue(whale,4)
    take(whale)
    assert not call(pending)['ok']
    expired=editor('expire',1,WHALE,issue(whale,4))
    assert '过期' in call(expired)['error']['message']
    bad=issue(whale,6)
    body=whale.read_bytes()
    try:
        whale.write_bytes(body[:500]+bytes([body[500]^1])+body[501:])
        assert not call(bad)['ok']
    finally:
        whale.write_bytes(body)
    assert before==set(output.rglob('*.png')) and not list(output.rglob('*.tmp'))
    print('PASS live preview removal, both revocations, new handoff, expiry, wrong role, wrong project, same-size mutation',flush=True)
    token=issue(whale,14)
    with ThreadPoolExecutor(max_workers=2) as pool:
        results=list(pool.map(call,[token,token]))
    assert sum(v['ok'] for v in results)==1
    one,=set(output.rglob('*.png'))-before
    compare(one,first,14)
    doc=make_guide([frame,one])
    assert len(Document(doc).inline_shapes)==2
    with ZipFile(doc) as package:
        for i,photo in enumerate([one,frame],1):
            assert package.read('word/media/image%d.png'%i)==photo.read_bytes()
        assert all('avi' not in part for part in package.namelist())
    print('PASS concurrent redemption yields one file, independent Office handoff, exact PNG embedding in two-step DOCX',flush=True)
    if '--limits' in sys.argv:
        completed=call(issue(longest,450,mode='limits'))
        assert completed['ok'] and completed['data']['frame']==completed['data']['frames']==450
        assert completed['data']['fps']==15
        compare(artifact(root,completed['data'],WHALE),decode(longest,sample=True),6)
        print('PASS real 30s at 15fps, all 450 indexed frames decoded with spot mask check and final frame exported',flush=True)
    if '--upgrade' in sys.argv:
        def register(folder,action):
            subprocess.run(['pwsh','-NoProfile','-File',folder/'tools/tools/register.ps1',action],check=True,timeout=20)
        register(root,'Uninstall')
        register(legacy,'Install')
        old=legacy/'tools/dist/servant-tools.exe'
        assert 'window.frame' not in subprocess.check_output([old,'--tool-catalog']).decode()
        assert frame.stem[-10:] in subprocess.check_output([host,'--extension-test','tools','最近成果 截图'],encoding='utf8',timeout=15)
        receipt=take(previous,folder=legacy)
        register(legacy,'Uninstall')
        register(root,'Install')
        request=editor('issue',1,receipt)
        assert re.fullmatch('/tools 录屏取帧 [A-F0-9]{32}',request)
        reply=call(request.split()[-1])
        assert reply['ok'] and reply['data']['frame']==1
        compare(artifact(root,reply['data'],WHALE),decode(previous),1)
        print('PASS original 0.19 recorder, installed rollback sees new stills, upgrade accepts prior handoff and first frame',flush=True)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with tempfile.TemporaryDirectory(prefix='servant-frames-') as directory:
        run(Path(directory))
