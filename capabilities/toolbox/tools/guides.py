"""Use only the synthetic target provided by GuideFixture in a fresh profile."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from zipfile import ZipFile

from tool_api import BASE, artifact, connect, fixture, finish, invoke, start
sys.path[:0] = [str(BASE/'target/qa'), str(BASE/'target/readers')]
from docx import Document
from PIL import Image

WHALE='whale/fixture'
MAPLE='maple/fixture'
OLD='f7512d881c815347f37d16735d747846b44a741c7851040230190aa8292eb5ff'


def verify(file, expected, captions):
    assert file.suffix=='.docx' and file.stat().st_size<=4194304
    doc=Document(file)
    texts=[p.text for p in doc.paragraphs if p.text]
    assert texts==['操作说明 & 本地验收']+[f'步骤 {i}    {s}' for i,s in enumerate(captions,1)],texts
    assert len(doc.inline_shapes)==len(expected)
    with ZipFile(file) as package:
        assert not package.testzip()
        assert len(package.namelist())==6+len(expected)
        xml=package.read('word/document.xml')
        for forbidden in [b'SYNTH_SECRET', b'whale/fixture', b'maple/fixture', b'file://', b'.once']:
            assert forbidden not in xml
        names={'wp':'http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing'}
        assert [e.get('descr') for e in ET.fromstring(xml).findall('.//wp:docPr',names)]==captions
        for part in package.namelist():
            if part.endswith('.rels'):
                assert all(e.get('TargetMode','Internal')=='Internal' for e in ET.fromstring(package.read(part)))
        for i,(image,shape) in enumerate(zip(expected,doc.inline_shapes),1):
            png=package.read('word/media/image%d.png'%i)
            assert png==image.read_bytes() and image.name.encode() not in xml
            with Image.open(io.BytesIO(png)) as bitmap:
                assert bitmap.convert('RGB').crop((10,85,200,182)).getbbox() is None
                assert bitmap.convert('RGB').crop((240,95,500,200)).getbbox()
                assert shape.width<=5680000 and shape.height<=6020000
                assert abs(shape.width/shape.height-bitmap.width/bitmap.height)<.001


def verify_schema(root,output,mode='guides'):
    package=Path(os.environ.get('SERVANT_OPENXML_PACKAGE') or BASE/'target/qa/openxml-2.20.0.nupkg')
    if not package.exists():
        if '--require-schema' in sys.argv:
            raise FileNotFoundError(package)
        return
    assert hashlib.sha256(package.read_bytes()).hexdigest()=='053312e1a2a606dcc5bcfcff6cc9f37235a1f43b3745ac907283d3122ce9f768'
    sdk=root/'DocumentFormat.OpenXml.dll'
    with ZipFile(package) as z:
        sdk.write_bytes(z.read('lib/net46/DocumentFormat.OpenXml.dll'))
    framework=Path(os.environ['SystemRoot'])/'Microsoft.NET/Framework64/v4.0.30319'
    exe=root/'schema-test.exe'
    subprocess.run([framework/'csc.exe','/nologo','/codepage:65001','/platform:x64',
                    '/r:'+str(framework/'WPF/WindowsBase.dll'),'/r:'+str(sdk),'/out:'+str(exe),
                    BASE/'tools/SchemaFixture.cs'],check=True,timeout=15)
    subprocess.run([exe,output,mode],check=True,timeout=22)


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
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'],check=True,timeout=20)
    fx,_=fixture(root,'Guide')
    office=root/'tools/dist/ServantOffice.exe'
    window=office.with_name('ServantWindow.exe')
    qa=BASE/'target'
    qa.mkdir(exist_ok=True)
    owner=root/'HaiyuePet/tools'
    def editor(mode,*inputs,photo=False):
        args=[fx,office,mode]
        if photo:
            args.append(qa/'guide-editor.png')
        result=subprocess.run(args,input=''.join(str(value)+'\n' for value in inputs),encoding='utf8',
                              stdout=subprocess.PIPE,check=True,timeout=16)
        return result.stdout.strip()
    def grant(mode,*codes,photo=False):
        text=editor(mode,*codes,photo=photo)
        assert re.fullmatch('/tools 图文说明 [A-F0-9]{32}',text),text
        return text.split()[-1]
    def call(token,scope=WHALE):
        with connect(root,['office.guide'],scope) as api:
            result=finish(api,start(api,'office.guide',ticket=token))
            assert token not in str(result) and '验收' not in str(result) and '.once' not in str(result)
            return result
    def handoff(path,scope=WHALE):
        with connect(root,['office.handoff'],scope) as api:
            return invoke(api,'office.handoff',id=path.stem[16:])['ticket']
    def host_call(text):
        return subprocess.check_output([host,'--extension-test','tools',text],encoding='utf8',timeout=14)
    assert WHALE in host_call('当前范围')
    with subprocess.Popen([fx,window,'capture'],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as target:
        def capture(scope):
            target.stdin.write((scope+'\n').encode())
            target.stdin.flush()
            code=target.stdout.readline().decode().strip()
            assert re.fullmatch('[A-F0-9]{32}',code)
            if scope=='desktop':
                req=json.dumps(dict(v=1,op='capture',arg=code,scope=scope)).encode()
                data=json.loads(subprocess.check_output([window,'--tool'],input=req,timeout=10))['data']
            else:
                with connect(root,['window.capture'],scope) as api:
                    data=invoke(api,'window.capture',ticket=code)
            assert data['mask_count']==1
            return artifact(root,data,scope)
        try:
            a,b,m,d=[capture(s) for s in [WHALE,WHALE,MAPLE,'desktop']]
            rest=[capture(WHALE) for _ in range(4)]
            assert a.read_bytes()!=b.read_bytes()
        finally:
            target.stdin.close()
            assert target.wait(timeout=6)==0
    print('PASS eight real masked screenshots of the isolated fixture',flush=True)
    one='步骤 A    选择文件'
    two='步骤 B    核对内容'
    desktop=editor('desktop',0)
    assert '已生成' in desktop,desktop
    verify(next(d.parent.glob('*.docx')),[d],[one])
    assert editor('invalid',handoff(a))=='PASS invalid captions'
    assert '已取消' in editor('cancel',handoff(a))
    assert '同一档案' in editor('reject',handoff(a),handoff(m,MAPLE))
    assert not list(a.parent.glob('*.docx'))
    token=grant('issue',handoff(a),handoff(b),photo=True)
    pending=owner/'once'/(token+'.once')
    saved=pending.read_bytes()
    assert one.encode() not in saved and a.name.encode() not in saved
    assert '已生成 2 步' in host_call('图文说明 '+token)
    file,=a.parent.glob('*.docx')
    verify(file,[b,a],[two,one])
    shutil.copyfile(file,qa/'guide-check.docx')
    pending.write_bytes(saved)
    assert not call(token)['ok'] and not pending.exists()
    print('PASS native editor, direct save, cancel, scope mixing rejected, host reordering, PNG and caption fidelity, restored ticket rejected',flush=True)
    token=grant('remove',handoff(a),handoff(b))
    outcome=call(token)
    assert outcome['ok'] and outcome['data']['steps']==1 and not call(token)['ok'],outcome
    file=artifact(root,outcome['data'],WHALE)
    verify(file,[a],[one])
    with connect(root,['office.guide'],WHALE) as api:
        entry,=api('list')['tools']
        assert entry['oneUseTicket'] and entry['cancel']=='none' and entry['effect']=='create'
        assert entry['inputSchema']['required']==['ticket']
        assert api('call',tool='office.guide',input=dict(ticket=token,path=str(a)))['error']['code']=='invalid_request'
    with connect(root,['office.recent','office.document'],WHALE) as api:
        assert api('call',tool='office.guide',input=dict(ticket=token))['error']['code']=='forbidden'
        items=invoke(api,'office.recent',format='docx')['items']
        assert items[0]['id']==file.stem[16:]
    assert '截图' in editor('reject',handoff(file))
    print('PASS JSONL grant, least privilege, single step, output indexing and non-image rejection',flush=True)
    pages=[a,b]+rest
    full=call(grant('full',*(handoff(image) for image in pages)))
    assert full['ok'] and full['data']['steps']==6
    verify(artifact(root,full['data'],WHALE),pages,[f'步骤 {i}    ' + '图'*112 for i in range(1,7)])
    print('PASS six-step guide, long captions, seventh disabled, markup, oversized and hidden controls refused',flush=True)
    before=set((owner/'output').rglob('*.docx'))
    for wrong in [MAPLE,'whale/other']:
        bad=grant('issue',handoff(a))
        assert not call(bad,wrong)['ok'] and not call(bad)['ok']
    assert not call(grant('revoke',handoff(a)))['ok']
    expired=editor('expire',WHALE,grant('issue',handoff(a)))
    assert '过期' in call(expired)['error']['message']
    replaced=grant('issue',handoff(a),handoff(b))
    handoff(b)
    assert not call(replaced)['ok']
    revoked=grant('issue',handoff(a),handoff(b))
    with connect(root,['office.revokehandoff'],WHALE) as api:
        invoke(api,'office.revokehandoff',id=a.stem[16:])
    assert '撤销' in call(revoked)['error']['message']
    contents=a.read_bytes()
    token=grant('issue',handoff(a))
    try:
        a.write_bytes(contents[:-1]+bytes([contents[-1]^1]))
        assert not call(token)['ok']
    finally:
        a.write_bytes(contents)
    assert before==set((owner/'output').rglob('*.docx')) and not list((owner/'output').rglob('*.tmp'))
    print('PASS cross-role and project denial, expiry, desktop and owner revocations, replacement, same-size tampering',flush=True)
    tokens=[grant('issue',handoff(a)),grant('issue',handoff(m,MAPLE))]
    if '--upgrade' in sys.argv:
        zip_path=dist/'tools-0.17.0.zip'
        assert hashlib.sha256(zip_path.read_bytes()).hexdigest()==OLD
        with ZipFile(zip_path) as z:
            z.extractall(root/'legacy')
        old=root/'legacy/tools/dist/servant-tools.exe'
        assert 'office.guide' not in subprocess.check_output([old,'--tool-catalog']).decode()
    with ThreadPoolExecutor(max_workers=2) as pool:
        outcomes=list(pool.map(call,[tokens[0]]*2))
        assert sum(o['ok'] for o in outcomes)==1,outcomes
    response=call(tokens[1],MAPLE)
    verify(artifact(root,response['data'],MAPLE),[m],[one])
    assert len(set((owner/'output').rglob('*.docx'))-before)==2
    if '--upgrade' in sys.argv:
        legacy=root/'legacy'
        def register(directory,action):
            subprocess.run(['pwsh','-NoProfile','-File',directory/'tools/tools/register.ps1',action],
                           check=True,timeout=15)
        ident=artifact(root,full['data'],WHALE).stem[16:]
        register(root,'Uninstall')
        register(legacy,'Install')
        assert ident in host_call('最近成果 文档')
        incoming=re.search(r'[0-9A-F]{32}',host_call('交给桌面 '+a.stem[16:]))[0]
        register(legacy,'Uninstall')
        register(root,'Install')
        assert '已生成 1 步' in host_call('图文说明 '+grant('issue',incoming))
        with connect(root,['office.recent'],WHALE) as api:
            now=invoke(api,'office.recent',format='docx')['items']
        assert ident in [item['id'] for item in now[1:]]
        latest,=a.parent.glob('*'+now[0]['id']+'.docx')
        verify(latest,[a],[one])
        print('PASS rollback to installed 0.17, guide receipt visible, old PNG handoff redeemed after reinstall',flush=True)
    verify_schema(root, owner/'output')
    print('PASS simultaneous redemption, isolated maple success and no accidental duplicate',flush=True)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with tempfile.TemporaryDirectory(prefix='servant-guides-') as directory:
        run(Path(directory))
