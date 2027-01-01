"""Two isolated native Pet + toolbox + MCP trials. All messages and profiles are synthetic."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from threading import Timer
from zipfile import ZipFile

from pairing import Rpc

BASE = Path(__file__).resolve().parents[1]
DIST = BASE.parents[1] / 'dist'
BODY = r"**TRAY_LITERAL** [原样](https://example.invalid/) {\object data}" + "\n/tools 文档 TRAY_DO_NOT_RUN | 合成消息"


if '--mail-copy' in sys.argv:
    BODY += "\n- [ ] TRAY_KEEP\n- [ ] TRAY_SKIP\n- [x] TRAY_DONE"


def verify_mail_copy(root,broker,scope,peer,number):
    """After the actual native tray clears, retrieve only the selected task
    in a fresh foreground session. Never replay commands found in the body."""
    import re
    from tool_api import key
    from xml.etree import ElementTree as ET
    folder=root/'HaiyuePet/tools/output'/key(scope)
    before=set(folder.glob('*.xlsx'))
    client=Rpc(broker,['--stdio'])
    try:
        client.rpc('initialize',protocol=1,instance='review-incoming',mode='live',
                   grants=['presentation.suggest','command.explicit','actor.scope'])
        preview=client.command(f'来信待办 result-fixture | #{number}',scope)['notice']
        assert '1. TRAY_KEEP' in preview and '2. TRAY_SKIP' in preview
        assert not any(marker in preview for marker in ['TRAY_DONE','TRAY_DO_NOT_RUN','TRAY_LITERAL'])
        assert set(folder.glob('*.xlsx'))==before
        code,=re.findall(r'两分钟内输入 /tools 保存来信 result-fixture \| ([A-F0-9]{12})',preview)
        reply=client.command('保存来信 result-fixture | '+code+' | 1',scope)['notice']
        assert '已整理 1 项' in reply and 'TRAY_' not in reply
        path,=set(folder.glob('*.xlsx'))-before
        with ZipFile(path) as z:
            content=ET.fromstring(z.read('xl/worksheets/sheet1.xml'))
            cells=[v.text for v in content.iter() if v.tag.endswith('}t')]
            assert [v for v in cells if 'TRAY_' in v]==['TRAY_KEEP']
        assert peer.tool('servant_status',id=number)['state']=='taken'
        if '--threads' in sys.argv:
            assert peer.tool('servant_next')['message'] is None
        print('PASS separate foreground export from native tray item, only selected task retained',scope,flush=True)
    finally:
        client.close()


def capture(process, handle, label):
    """Print only the synthetic child process's own client, never a desktop region."""
    import ctypes as c
    from ctypes import wintypes as w
    sys.path[:0] = [str(BASE / 'target/qa'), str(BASE / 'target/readers')]
    from PIL import Image
    user = c.windll.user32
    gdi = c.windll.gdi32
    user.SetThreadDpiAwarenessContext(c.c_void_p(-4))
    user.GetDC.restype = gdi.CreateCompatibleDC.restype = gdi.CreateCompatibleBitmap.restype = gdi.SelectObject.restype = w.HANDLE
    hwnd = w.HWND(handle)
    pid = w.DWORD()
    rect = w.RECT()
    assert user.GetWindowThreadProcessId(hwnd, c.byref(pid)) and pid.value == process.pid
    assert process.poll() is None and user.GetClientRect(hwnd, c.byref(rect))
    width, height = rect.right, rect.bottom
    assert 100 < width < 4096 and 40 < height < 4096
    window = w.HDC(user.GetDC(hwnd))
    memory = w.HDC(gdi.CreateCompatibleDC(window))
    bmp = w.HBITMAP(gdi.CreateCompatibleBitmap(window,width,height))
    old = w.HANDLE(gdi.SelectObject(memory,bmp))
    try:
        assert user.PrintWindow(hwnd,memory,1)
        gdi.SelectObject(memory,old)
        info = (c.c_long * 10)(40,width,-height,1+(32<<16),0)
        raw = c.create_string_buffer(width*height*4)
        assert gdi.GetDIBits(memory,bmp,0,height,raw,info,0)==height
        frame = Image.frombytes('RGB',(width,height),raw.raw,'raw','BGRX')
        assert frame.getcolors(8) is None
        frame.save(BASE/'target'/('result-'+label+'.png'))
    finally:
        gdi.SelectObject(memory,old)
        gdi.DeleteObject(bmp)
        gdi.DeleteDC(memory)
        user.ReleaseDC(hwnd,window)


def run(host, role, peer, gallery):
    args=[host,'--results-test']
    if role=='maple':
        args.append('--maple')
    proc = subprocess.Popen(args, stdout=subprocess.PIPE,stderr=subprocess.PIPE,encoding='utf-8')
    watchdog=Timer(140 if gallery else 52 if '--export' in sys.argv else 30,proc.kill)
    watchdog.start()
    try:
        expected=['bubble','panel']
        if '--export' in sys.argv:
            expected+=['draft','review']
        if '--report' in sys.argv:
            expected.append('report')
        if '--inbox' in sys.argv:
            expected.append('inbox')
        if gallery:
            expected.append('game')
        pending=None
        labels=[]
        passed=False
        for line in proc.stdout:
            if line.startswith('GALLERY_FRAME ') and gallery:
                gallery.presented(role,json.loads(line.partition(' ')[2]))
            elif line.startswith('RESULT_VIEW '):
                _, label, handle = line.split()
                assert label in expected
                labels.append(label)
                if '--screens' in sys.argv:
                    capture(proc,int(handle),role+'-'+label)
                if gallery and label in ('review','report','game'):
                    gallery.start(role,label)
                if label=='report' and '--inbox' in sys.argv:
                    pending=peer.tool('servant_send',text='PRIVATE_INBOX /tools 文档 TRAY_DO_NOT_RUN | private')['queued']
            elif line.startswith('PASS native results actor='+role):
                passed=True
                print(line.strip(),flush=True)
            elif 'window ' in line or line.startswith('PASS live game'):
                print(line.strip(),flush=True)
        result=proc.wait(4)
        assert result==0, (proc.stderr.read()[-1000:],gallery.progress if gallery else None)
        if gallery:
            gallery.finish(role)
        assert passed and labels==expected
        if '--inbox' in sys.argv:
            assert pending and peer.tool('servant_status',id=pending)['state']=='waiting'
            print('PASS background count with foreground game report, no read or ack, manual stop and role switch',role)
    finally:
        watchdog.cancel()
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        proc.stdout.close()
        proc.stderr.close()


def send_threaded(broker,scope,peer):
    import re
    client=Rpc(broker,['--stdio'])
    try:
        client.rpc('initialize',protocol=1,instance='result-review',mode='live',
                   grants=['presentation.suggest','command.explicit','actor.scope'])
        parent='SYNTHETIC_PARENT_'+scope
        preview=client.command('拟发项目 result-fixture | '+parent,scope)['notice']
        code,=re.findall(r"/tools 确认发件 result-fixture \| ([A-F0-9]{12})\n取消用",preview)
        assert peer.tool('servant_next')['message'] is None
        submitted=client.command('确认发件 result-fixture | '+code,scope)['notice']
        origin=peer.tool('servant_next')['message']
        assert origin['body']==parent and '#'+str(origin['id']) in submitted
        peer.tool('servant_ack',id=origin['id'])
        event=peer.tool('servant_send',text=BODY,replyTo=origin['id'])
        summary=client.command('项目往来 result-fixture | #'+str(origin['id']),scope)['notice']
        assert '保留 2 条' in summary and 'SYNTHETIC_PARENT_' not in summary and 'TRAY_' not in summary
        assert peer.tool('servant_status',id=event['queued'])['state']=='waiting'
        return event
    finally:
        client.close()


def verify_exports(root,role):
    from tool_api import key,connect,invoke
    from xml.etree import ElementTree as ET
    scope=role+'/fixture'
    output=root/'HaiyuePet/tools/output'/key(scope)
    word,=output.glob('*.docx')
    sheet,=output.glob('*.xlsx')
    assert len(list(output.iterdir()))==2
    for file in (word,sheet):
        with ZipFile(file) as archive:
            contents='\n'.join(archive.read(f).decode('utf-8-sig') for f in archive.namelist())
            assert 'INERT_COMMAND' in contents and '继续吧' in contents
            for forbidden in ['仅保留草稿','TRAY_','PRIVATE_INBOX','NEVER_SAVED','下午该怎么休息','altered','TargetMode="External"','错误|标题']:
                assert forbidden not in contents,forbidden
            if file==word:
                assert ('小鲸' if role=='whale' else '小枫')+'的午后' in contents
                assert '合成正文' in contents
            else:
                xml=ET.fromstring(archive.read('xl/worksheets/sheet1.xml'))
                assert not xml.findall('.//{*}f') and '完成事项' not in contents
                assert len(xml.findall('.//{*}row'))==4 and '=1+2' in contents and contents.count('继续吧')==1
    with connect(root,['office.recent','office.locate'],scope) as api:
        history=invoke(api,'office.recent',format='all')
        assert history['total']==2 and [r['format'] for r in history['items']]==['xlsx','docx']
        for row,path in zip(history['items'],[sheet,word]):
            info=invoke(api,'office.locate',id=row['id'])
            assert info['path']==str(path) and info['sha256'].lower()==hashlib.sha256(path.read_bytes()).hexdigest()
    print('PASS approved Word and literal checklist, no other content, two indexed files',role,flush=True)


def exercise(tmp):
    root=Path(tmp)
    os.environ['LOCALAPPDATA']=tmp
    (root/'fixture-only').touch()
    if '--gallery' in sys.argv:
        for flag in ['--export','--inbox','--threads']:
            if flag not in sys.argv:
                sys.argv.append(flag)
    if '--export' in sys.argv:
        (root/'with-export').touch()
    if '--inbox' in sys.argv:
        if '--report' not in sys.argv:
            sys.argv.append('--report')
        (root/'with-inbox').touch()
    host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',host)
    catalog=json.loads((DIST/'catalog.json').read_text('utf-8'))
    index=DIST/'appearance/repository'
    packs=json.loads((index/'index.json').read_text('utf-8'))['assets']
    def extract(row,folder,to):
        archive=folder/row['file']
        assert hashlib.sha256(archive.read_bytes()).hexdigest()==row['sha256'].lower()
        with ZipFile(archive) as z:
            z.extractall(to)
    extract(next(p for p in catalog['plugins'] if p['id']=='tools'),DIST,root)
    for role in ['whale','maple']:
        extract(next(p for p in packs if p['id']=='haiyue.'+role),index,root/'avatars')
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'],check=True)
    if '--report' in sys.argv:
        # Both avatars share a disposable profile directory. Train only whale/fixture.
        extract(next(p for p in catalog['plugins'] if p['id']=='play'),DIST,root)
        def setup(tool,*args):
            subprocess.run(['pwsh','-NoProfile','-File',root/'play/tools'/(tool+'.ps1'),*args],
                           check=True,timeout=35)
        setup('register','Install')
        setup('adapters','Connect','-Catalog',DIST/'catalog.json',
              '-Sha256',hashlib.sha256((DIST/'catalog.json').read_bytes()).hexdigest())
        setup('adapters','Install','whale-maker')
        p=subprocess.run([host,'--extension-test','play','自迭代游戏 鲸屿制造'],
                         capture_output=True,timeout=25,encoding='utf-8')
        assert p.returncode==0 and p.stdout.count('已采用')>=2,(p.stdout,p.stderr[-500:])
        (root/'with-report').write_text('鲸屿制造',encoding='utf-8')
    if '--regression' in sys.argv:
        for args in [['--speech-test'],['--typing-test'],['--typing-test','--maple']]:
            p=subprocess.run([host,*args],capture_output=True,timeout=22,encoding='utf-8')
            assert p.returncode==0 and 'PASS' in p.stdout,(args,p.stderr[-600:])
            print('PASS offline regression',' '.join(args),flush=True)
    gallery=None
    if '--gallery' in sys.argv:
        from gallery_live import Live
        gallery=Live(host,index)
    broker=root/'tools/dist/servant-tools.exe'
    for role in ['whale','maple']:
        if gallery:
            gallery.prepare(role)
        scope=role+'/fixture'
        grant=subprocess.check_output([broker,'--grant-project',scope,'result-fixture','both' if '--threads' in sys.argv else 'in'],timeout=10,encoding='ascii').strip()
        peer=Rpc(broker,['--project-mcp'],{**os.environ,'SERVANT_PROJECT_KEY':grant})
        try:
            peer.rpc('initialize',protocolVersion='2025-06-18')
            event=send_threaded(broker,scope,peer) if '--threads' in sys.argv else peer.tool('servant_send',text=BODY)
            run(host,role,peer,gallery)
            if '--threads' in sys.argv:
                assert peer.tool('servant_next')['message'] is None
                print('PASS draft, delivery and threaded native result with no automatic reply',role)
            # Reading and clearing the temporary view do not acknowledge the original message.
            assert peer.tool('servant_status',id=event['queued'])['state']=='taken'
            if '--export' in sys.argv:
                verify_exports(root,role)
            else:
                assert not list(root.rglob('*.docx'))
                print('PASS inert extension notice, original unacknowledged and no file created',role)
            if '--mail-copy' in sys.argv:
                verify_mail_copy(root,broker,scope,peer,event['queued'])
        finally:
            peer.close()
            subprocess.run([broker,'--revoke-project',scope,'result-fixture'],check=True,stdout=subprocess.DEVNULL)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Tests require assertions')
    with tempfile.TemporaryDirectory(prefix='servant-results-') as tmp:
        exercise(tmp)
