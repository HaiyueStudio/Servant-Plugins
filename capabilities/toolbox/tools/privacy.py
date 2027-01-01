"""Validate only the approved synthetic window in check.ps1's disposable profile."""
from pathlib import Path
import io
import json
import os
import struct
import subprocess
import sys
import hashlib
import time
from zipfile import ZipFile

from tool_api import BASE, OWNER, OTHER, connect, artifact, start, finish, wait_stream

if not __debug__:
    raise RuntimeError('Assertions required')
work = Path(sys.argv[1]).resolve()
assert work.name.startswith('servant-tools-') and work == Path(os.environ['LOCALAPPDATA']).resolve()
assert (work / 'privacy-ready.txt').is_file()
out = work / 'HaiyuePet/tools/output'
if '--pixels' in sys.argv:
    sys.path[:0] = [str(BASE / 'target/readers'),str(BASE / 'target/qa')]
    from PIL import Image

def ticket(name):
    return (work / (name+'.txt')).read_text()

def pixels(image, gui, jpeg):
    assert image.size == ((380,168) if gui else (212,154))
    rgb=image.convert('RGB')
    # Relative to the crop, including two masks crossing crop boundaries.
    masks = [(0,0,104,70), (144,60,272,156)] if gui else [(0,0,80,70), (102,62,212,142)]
    # JPEG edges may include neighbouring visible pixels. Inspect interior blocks.
    margin = 16 if jpeg else 0
    for left,top,right,bottom in masks:
        patch = rgb.crop((left+margin,top+margin,right-margin,bottom-margin))
        assert max(hi for _,hi in patch.getextrema()) <= (4 if jpeg else 0), patch.getextrema()
    visible=rgb.crop((119,20,129,141) if gui else (88,15,94,140))
    assert max(hi for _,hi in visible.getextrema()) > 130, visible.getextrema()

def verify(path, gui=False, length=None, changing=False):
    assert path.is_file() and path.parent.parent.resolve() == out.resolve()
    data=path.read_bytes()
    if path.suffix == '.png':
        assert struct.unpack_from('>II',data,16) == ((380,168) if gui else (212,154))
        if '--pixels' in sys.argv:
            with Image.open(io.BytesIO(data)) as still:
                pixels(still,gui,False)
        return 1
    assert path.suffix=='.avi' and data[:4]==b'RIFF' and data[8:12]==b'AVI '
    index=data.rindex(b'idx1')
    movi=data.index(b'movi')
    count=struct.unpack_from('<I',data,index+4)[0]//16
    assert count==struct.unpack_from('<I',data,data.index(b'avih')+24)[0]
    assert len(data)==index+8+16*count
    if length is not None:
        assert count==length
    else:
        assert 1<=count<40
    signals=set()
    for i in range(count):
        tag,_,offset,size=struct.unpack_from('<4sIII',data,index+8+16*i)
        pos=movi+offset
        assert tag==data[pos:pos+4]==b'00dc'
        if '--pixels' in sys.argv:
            with Image.open(io.BytesIO(data[pos+8:pos+8+size])) as frame:
                if changing:
                    x,y=map(int,ticket('centers').split(','))
                    assert max(hi for _,hi in frame.crop((x-5,y-5,x+5,y+5)).getextrema())<=4
                    r,g,b=frame.getpixel((x+40,y))
                    assert abs(g-r)>130,(r,g,b)
                    signals.add(g>r)
                else:
                    pixels(frame,gui,True)
    if changing and '--pixels' in sys.argv:
        assert signals=={False,True},signals
        print('PASS moving synthetic content stayed black beside changing unmasked pixels',count,'frames')
    return count

def downgrade():
    package=BASE.parents[1]/'dist/tools-0.7.0.zip'
    assert hashlib.sha256(package.read_bytes()).hexdigest()=='a3d1b56ede042049f7377dde6d0bbe09c46ea782a3da97cb4d8860323122bfcf'
    old=work/'PreviousWindow.exe'
    with ZipFile(package) as z:
        old.write_bytes(z.read('tools/dist/ServantWindow.exe'))
    before=set(out.rglob('*'))
    for name in ('maskOld','maskOldFree'):
        request=dict(v=1,op='capture',arg=ticket(name),scope=OWNER)
        reply=subprocess.run([old,'--tool'],input=json.dumps(request).encode(),capture_output=True,timeout=8)
        assert reply.returncode==1 and '授权动作不符' in json.loads(reply.stdout)['message']
    assert before==set(out.rglob('*'))
    print('PASS tools 0.7.0 refused both masked grants before capture')

def headless():
    if '--legacy' in sys.argv:
        downgrade()
    with connect(work,['window.capture'],OTHER) as api:
        wrong=finish(api,start(api,'window.capture',ticket=ticket('maskWrong')))
        assert not wrong['ok'] and '范围不匹配' in wrong['error']['message']
    with connect(work,['window.capture','window.record']) as api:
        mismatch=finish(api,start(api,'window.record',ticket=ticket('maskMismatch')))
        assert not mismatch['ok'] and '授权动作不符' in mismatch['error']['message']
        count=0
        for name in ('maskStill','maskClip','maskStop'):
            op='window.capture' if name=='maskStill' else 'window.record'
            job=start(api,op,ticket=ticket(name))
            if name=='maskStop':
                wait_stream(work)
                assert api('cancel',job=job)['state']=='stopping'
            result=finish(api,job)
            assert result['ok'] and '含 2 处固定遮挡' in result['message'],result
            info=result['data']
            n=verify(artifact(work,info),length=8 if name=='maskClip' else None)
            assert (info['width'],info['height'],info['mask_count'],info['frames'])==(212,154,2,n)
            assert info['fps']=={'maskStill':0,'maskClip':8,'maskStop':10}[name]
            assert info['stopped_early']==(name=='maskStop')
            assert not {'window','ticket','title','masks','area'}.intersection(info)
            count+=n
        full=finish(api,start(api,'window.record',ticket=ticket('changing')))
        assert full['ok'] and full['data']['mask_count']==1,full
        verify(artifact(work,full['data']),length=16,changing=True)
        replay=finish(api,start(api,'window.capture',ticket=ticket('maskStill')))
        assert not replay['ok'] and '已用过' in replay['error']['message']
        before=set(out.rglob('*.avi'))
        job=start(api,'window.record',ticket=ticket('maskResize'))
        wait_stream(work)
        flag=work/'privacy-resize'
        flag.touch()
        try:
            rejected=finish(api,job)
            assert not rejected['ok'] and '尺寸变化' in rejected['error']['message'],rejected
        finally:
            flag.unlink()
            time.sleep(.45)
        assert before==set(out.rglob('*.avi')) and not list(out.rglob('*.tmp'))
        print('PASS masked still, complete and stopped clips, resize rejection, scope and replay',count,'frames')

def desktop():
    direct=Path(ticket('ui-png'))
    count=verify(direct,True)+verify(Path(ticket('ui-avi')),True)
    candidates=[p for p in out.rglob('*.png') if p!=direct and
                struct.unpack_from('>II',p.read_bytes(),16)==(380,168)]
    assert len(candidates)==1,candidates
    count+=verify(candidates[0],True)
    print('PASS desktop and Pet masked output',count,'frames')

if '--desktop' in sys.argv:
    desktop()
else:
    headless()
if '--pixels' in sys.argv:
    print('PASS independent PNG and all indexed MJPEG frame pixels')
