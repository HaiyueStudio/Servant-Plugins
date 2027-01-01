"""Exercise the packaged JSONL service and desktop forms with synthetic inputs only."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from zipfile import ZipFile

BASE = Path(__file__).resolve().parents[1]
OWNER = 'whale/studio'
OTHER = 'maple/studio'


def key(scope):
    return hashlib.sha256(scope.encode()).hexdigest().upper()[:24]


@contextmanager
def connect(root, allow=None, scope=OWNER):
    exe = root / 'tools/dist/servant-tools.exe'
    child = subprocess.Popen([exe, '--tool-api'], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def call(op, **args):
        req = dict(v=1, op=op, **args)
        child.stdin.write(json.dumps(req, ensure_ascii=False).encode() + b'\n')
        child.stdin.flush()
        reply = json.loads(child.stdout.readline())
        assert reply['v'] == 1
        return reply
    try:
        if allow:
            assert call('open', scope=scope, allow=allow)['ok']
        yield call
    finally:
        child.stdin.close()
        try:
            assert child.wait(8) == 0
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
            raise
        child.stdout.close()


def start(api, name, **fields):
    result = api('call', tool=name, input=fields)
    assert result.get('state') == 'started', result
    return result['job']


def finish(api, job, timeout=9):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        result = api('poll', job=job)
        if result.get('state') == 'finished':
            assert result['job'] == job and 'tool' in result
            return result
        assert result['state'] == 'running', result
        time.sleep(.025)
    raise AssertionError('No final reply')


def invoke(api, name, **fields):
    result = finish(api, start(api, name, **fields))
    assert result['ok'], result
    return result['data']


def artifact(root, data, scope=OWNER):
    path = Path(data['path'])
    assert path.parent == root / 'HaiyuePet/tools/output' / key(scope)
    assert data['bytes'] == path.stat().st_size > 0
    assert data['format'] == path.suffix[1:]
    return path


def wait_stream(root):
    until = time.monotonic() + 3
    while time.monotonic() < until:
        if list(root.rglob('*.avi.tmp')):
            time.sleep(.7)
            return
        time.sleep(.04)
    raise AssertionError('Recording did not start')


def window(root):
    def code(name):
        return (root / (name + '.txt')).read_text()
    with connect(root, ['window.capture'], OTHER) as api:
        result = finish(api, start(api, 'window.capture', ticket=code('wrong')))
        assert '范围不匹配' in result['error']['message'], result
        assert not (root / 'HaiyuePet/tools/output' / key(OTHER)).exists()
    with connect(root, ['window.form']) as api:
        summary=invoke(api, 'window.form', ticket=code('scopedForm'))
        assert summary=={'verified':2,'submitted':False},summary
        assert code('first')=='小鲸' and code('second')=='杭州' and code('clicked')=='小鲸小枫'
        print('PASS scoped form summary without text or button activation')
    with connect(root, ['window.capture', 'window.record', 'window.inspect']) as api:
        assert api('call', tool='window.capture', input={'ticket': 'invalid'})['error']['code'] == 'invalid_input'
        assert api('call', tool='window.invoke', input={'ticket': code('bound')})['error']['code'] == 'forbidden'
        assert not finish(api, start(api, 'window.capture', ticket=code('wrong')))['ok']
        png = artifact(root, invoke(api, 'window.capture', ticket=code('bound')))
        assert struct.unpack_from('>II', png.read_bytes(), 16) == (212, 154)
        assert not finish(api, start(api, 'window.capture', ticket=code('bound')))['ok']
        job = start(api, 'window.inspect', ticket=code('aborted'))
        status = api('cancel', job=job)
        if status['state'] != 'finished':
            status = finish(api, job)
        assert status['error']['code'] == 'cancelled', status
        job = start(api, 'window.record', ticket=code('boundedVideo'))
        assert api('cancel', job=job+1)['error']['code'] == 'unknown_job'
        wait_stream(root)
        assert api('cancel', job=job)['state'] == 'stopping'
        saved = finish(api, job)
        assert '提前停止' in saved['message'], saved
        assert artifact(root, saved['data']).read_bytes()[:4] == b'RIFF'
        start(api, 'window.record', ticket=code('disconnect'))
        wait_stream(root)
    assert not list(root.rglob('*.avi.tmp'))
    assert len(list((root / 'HaiyuePet/tools/output' / key(OWNER)).glob('*.avi'))) == 2
    with connect(root,['office.recent','office.locate']) as api:
        for fmt in ('png','avi'):
            items=invoke(api,'office.recent',format=fmt)['items']
            assert len(items)==(2 if fmt=='avi' else 1)
            for row in items:
                path=artifact(root,invoke(api,'office.locate',id=row['id']))
                assert path.suffix=='.'+fmt and path.stat().st_size==row['bytes']
    print('PASS actual PNG and both completed AVI files indexed and verified')
    print('PASS scoped capture, mismatched scope, replay, cancellation, stop to save, disconnect')


def fixture(root, name):
    compiler = Path(os.environ['SystemRoot']) / 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
    path = root / (name + 'Fixture.exe')
    subprocess.run([compiler, '/nologo', '/codepage:65001', '/platform:x64', '/target:exe',
                    '/r:System.Drawing.dll,System.Windows.Forms.dll', '/out:' + str(path),
                    BASE / ('tools/' + name + 'Fixture.cs')], check=True)
    return path, root / ('tools/dist/Servant' + name + '.exe')


def integration(root):
    os.environ['LOCALAPPDATA'] = str(root)
    version = json.loads((BASE / 'package.json').read_text('utf-8'))['version']
    with ZipFile(BASE.parents[1] / 'dist' / ('tools-' + version + '.zip')) as archive:
        archive.extractall(root)
    host = root / 'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2] / 'Servant/target/release/haiyue-pet.exe', host)
    subprocess.run(['pwsh', '-NoProfile', '-File', root / 'tools/tools/register.ps1', 'Install'], check=True)
    exe = root / 'tools/dist/servant-tools.exe'
    catalog = json.loads(subprocess.check_output([exe, '--tool-catalog']))
    ids = [t['id'] for t in catalog['tools']]
    assert len(ids) == len(set(ids)) == 29
    assert all(not t['inputSchema']['additionalProperties'] for t in catalog['tools'])
    assert all(t['oneUseTicket'] for t in catalog['tools'] if t['id'].startswith('window.'))
    assert not any('project' in item for item in ids)
    with connect(root) as api:
        assert api('list')['tools'] == catalog['tools']
        assert api('open', scope=OWNER, allow=['text.count', 'shell'])['error']['code'] == 'invalid_grant'
        assert api('open', scope=OWNER, allow=['text.count'])['ok']
        assert len(api('list')['tools']) == 1
        assert api('open', scope=OTHER, allow=ids)['error']['code'] == 'already_open'
        assert api('call', tool='office.document', input={'title':'x','body':'x'})['error']['code'] == 'forbidden'
        for bad in [dict(text='ok', scope='maple'), dict(text='abc', exe='bad'), dict(text=42)]:
            assert api('call', tool='text.count', input=bad)['error']['code'] == 'invalid_request'
        assert api('call', tool='text.count', input={'text':'鲸'*5400})['error']['code'] == 'invalid_input'
        job = start(api, 'text.count', text='小鲸  Hello-world\n🎮')
        assert api('call', tool='text.count', input={'text':'abc'})['error']['code'] == 'busy'
        counts = finish(api, job)['data']
        assert (counts['characters'], counts['han'], counts['words'], counts['lines']) == (14,2,1,2), counts
        assert api('poll', job=job)['error']['code'] == 'unknown_job'
    print('PASS 29 schema entries, least privilege, input rejection, one in-flight job')
    with connect(root, ids) as api:
        for blocked in ['project.reply', 'project.send', 'servant_send', '确认发件', '回复项目']:
            denial=api('call', tool=blocked, input={})
            assert not denial['ok'] and 'job' not in denial, denial
        sample='/tools 确认发件 test | 012345ABCDFF'
        assert invoke(api, 'text.unique', text=sample)['text']==sample
        assert not (root/'HaiyuePet/tools/mailboxes.sqlite3').exists()
        print('PASS project delivery remains outside tool API, command-like text is inert')
        assert invoke(api, 'text.unique', text='甲\r\n 甲 \n乙\n\n乙')['text'] == '甲\n乙'
        todo = invoke(api, 'text.tasks', text='- [ ] 复查\n~~~\n- [ ] 示例\n~~~\n- [x] 已做\n2. [ ] 填表')
        assert todo['text'] == '- [ ] 复查\n- [ ] 填表'
        assert invoke(api, 'text.tidy', text='   A\tB  \n\n\nC   D  ')['text'] == 'A B\n\nC D'
        assert invoke(api, 'text.tidy', text='<'*16000)['text'] == '<'*16000
        assert api('call', tool='office.document', input=dict(title='x|x',body='x'))['error']['code']=='invalid_input'
        doc = artifact(root, invoke(api, 'office.weekly', title='本周', sections=['交付', todo['text'], '待审']))
        with ZipFile(doc) as z:
            assert '复查' in z.read('word/document.xml').decode()
        sheet = artifact(root, invoke(api, 'office.budget', title='计划', body='项目,数量,单价;纸,3,1.2'))
        with ZipFile(sheet) as z:
            assert b'ROUND(' in z.read('xl/worksheets/sheet1.xml')
    print('PASS task extraction to weekly report, typed budget artifact, Unicode and escaped output')
    for op in ('columnchart', 'linechart'):
        with connect(root, ['office.'+op]) as api:
            info = invoke(api, 'office.'+op, title='阶段', body='阶段,目标,完成;首轮,3,2;次轮,4,5;复核,6,6')
            assert (info['chart'], info['series'], info['categories']) == (op,2,3)
            with ZipFile(artifact(root, info)) as z:
                assert '源数据' in z.read('xl/charts/chart1.xml').decode()
            assert api('call', tool='office.sheet', input=dict(title='越权', body='x;y'))['error']['code']=='forbidden'
    print('PASS independent chart grants, counts and native XLSX artifacts')
    with connect(root, ['flow.checklist']) as api:
        lines = '- [x] 已完成\n- [ ] =1+2\n- [ ] 买"画纸",三张\n- [ ] =1+2\n- [ ] /tools 发送项目 studio | 示例'
        info = invoke(api, 'flow.checklist', title='采购', body=lines)
        assert info['count'] == 3
        with ZipFile(artifact(root, info)) as z:
            xml = z.read('xl/worksheets/sheet1.xml').decode()
            assert '<f>' not in xml and '已完成' not in xml and '=1+2' in xml and '发送项目' in xml, xml
        rejected=finish(api,start(api,'flow.checklist',title='空清单',body='- [x] 已做'))
        assert '没有未勾选' in rejected['error']['message']
        assert api('call',tool='office.document',input={'title':'x','body':'x'})['error']['code']=='forbidden'
    print('PASS checklist composition, closed permissions, deduplication, literal formulas and command text')
    fx, office = fixture(root, 'Office')
    def issue():
        return subprocess.check_output([fx,office,doc,'append','','拟补充','scope='+OWNER]).decode().strip()
    with connect(root, ['office.revise'], OTHER) as api:
        bad = finish(api, start(api,'office.revise',ticket=issue()))
        assert '范围不匹配' in bad['error']['message'], bad
    with connect(root, ['office.revise']) as api:
        output = artifact(root, invoke(api,'office.revise',ticket=issue()))
        assert output != doc
        with ZipFile(output) as z:
            assert '拟补充' in z.read('word/document.xml').decode()
    print('PASS scoped revision, no cross-profile use')
    for command, word in [('工具目录','逐行去重'),('待办表 示例 | - [ ] 制作报表','已整理 1 项待办'),('字数统计 小鲸 ABC','2 个汉字'),('提取待办 - [ ] 小枫','小枫')]:
        output = subprocess.check_output([host,'--extension-test','tools',command],stderr=subprocess.STDOUT,timeout=15)
        assert word.encode() in output, output
    print('PASS real native host directory and text commands')
    frame = BASE / 'target/text-fixture.png'
    frame.parent.mkdir(parents=True,exist_ok=True)
    subprocess.run([*fixture(root, 'Text'),frame],timeout=10,check=True)
    subprocess.run(['node', BASE / 'tools/tool-client.mjs', exe],check=True,timeout=25)
    with (root / 'tools/dist/ServantText.exe').open('ab') as app:
        app.write(b'changed')
    with connect(root,['text.count']) as api:
        result = finish(api,start(api,'text.count',text='a'))
        assert '工具文件已变更' in result['error']['message']
    for bad in [b'{' + b'x'*65536 + b'\n',b'{"op":"list","v":1}']:
        err = json.loads(subprocess.check_output([exe,'--tool-api'],input=bad,timeout=4))
        assert err['error']['code']=='bad_frame'
    print('PASS executable integrity and rejected malformed framing')


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('Tests require assertions')
    if len(sys.argv)==3 and sys.argv[1]=='--window':
        window(Path(sys.argv[2]))
    else:
        with tempfile.TemporaryDirectory(prefix='servant-api-') as folder:
            integration(Path(folder))
