"""Exercise only the synthetic form created by ChoiceFixture. No desktop enumeration."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from threading import Timer
from zipfile import ZipFile

from tool_api import BASE, connect, start, finish

WHALE = 'whale/fixture'
MAPLE = 'maple/fixture'


def install(root):
    os.environ['LOCALAPPDATA'] = str(root)
    version = json.loads((BASE / 'package.json').read_text('utf-8'))['version']
    with ZipFile(BASE.parents[1] / 'dist' / ('tools-' + version + '.zip')) as archive:
        archive.extractall(root)
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe', root/'HaiyuePet.exe')
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'], check=True, timeout=20)
    lib=Path(os.environ['SystemRoot'])/'Microsoft.NET/Framework64/v4.0.30319'
    sources=[BASE/'apps'/(n+'.cs') for n in ('Common','Recent','RecentForm','Window','Movie','FormFill','Plan','PlanEditor','Choice','ChoicePicker','Region','Privacy')]
    subprocess.run([lib/'csc.exe','/nologo','/codepage:65001','/target:exe','/platform:x64',
                    '/main:ChoiceFixture','/out:'+str(root/'only-sample.exe'),'/lib:'+str(lib/'WPF'),
                    '/r:System.Security.dll,System.Drawing.dll,System.Windows.Forms.dll,System.Web.Extensions.dll,'
                    'UIAutomationClient.dll,UIAutomationTypes.dll,WindowsBase.dll',
                    *sources,BASE/'tools/ChoiceFixture.cs'], check=True,timeout=18)


@contextmanager
def sample(root):
    with subprocess.Popen([root/'only-sample.exe'],stdout=subprocess.PIPE,stdin=subprocess.PIPE) as target:
        timer=Timer(120,target.kill)
        timer.start()

        def request(op,args='',mode='issue',actor=WHALE,picture=None,**fields):
            if picture and os.environ.get('SERVANT_QA_IMAGES'):
                fields['picture']=str(Path(os.environ['SERVANT_QA_IMAGES'])/('choice-'+picture+'.png'))
            payload=dict(op=op,args=args,mode=mode,scope=actor,**fields)
            target.stdin.write(json.dumps(payload).encode()+b'\n')
            target.stdin.flush()
            data=json.loads(target.stdout.readline())
            assert 'SYNTH_PRIVATE' not in str(data), 'unexpected option in response'
            state=data.get('state',data)
            assert not state.get('open') and not state.get('submits'), 'unexpected expansion or submission'
            if data.get('prompt'):
                assert 'Servant synthetic choices' in data['prompt']
                if op=='plan':
                    for step in args.split('；'):
                        assert ' | '.join(cell.strip() for cell in step.split('|')) in data['prompt']
                else:
                    assert args in data['prompt']
                if mode=='issue':
                    assert actor in data['prompt']
            return data
        try:
            yield request
        finally:
            target.stdin.close()
            try:
                assert target.wait(timeout=8)==0
            except subprocess.TimeoutExpired:
                target.kill()
                target.wait()
                raise
            finally:
                timer.cancel()


def grant(ui,op,args,actor=WHALE):
    response=ui(op,args,actor=actor)
    label={'plan':'组合填表','check':'设置勾选','select':'下拉选择'}[op]
    assert response['prompt'] and re.fullmatch('/tools '+label+' [0-9A-F]{32}',response['text']),response['text']
    return response['text'].split()[-1]


def call(api,op,ticket):
    response=finish(api,start(api,'window.'+op,ticket=ticket),timeout=19 if op=='plan' else 9)
    assert 'SYNTH_PRIVATE' not in str(response)
    return response


def host(root,line,expected):
    value=subprocess.check_output([root/'HaiyuePet.exe','--extension-test','tools',line],encoding='utf8',timeout=13)
    assert expected in value and 'SYNTH_PRIVATE' not in value, value
    return value


def exercise(root):
    install(root)
    permissions=['window.check','window.select']
    with sample(root) as ui:
        ui('rewrite')
        exe=root/'tools/dist/servant-tools.exe'
        config=dict(executable=str(exe),sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),scope=MAPLE,
                    check=grant(ui,'check','提醒 | 选中',MAPLE),select=grant(ui,'select','频率 | 每周',MAPLE))
        subprocess.run(['node',BASE/'tools/choice-client.mjs'],input=json.dumps(config).encode(),check=True,timeout=23)
        assert ui('state')['toggles']==1 and ui('state')['changes']==2

    with sample(root) as ui:
        inspected=host(root,'查看控件 '+ui('inspect')['ticket'],'复选框 提醒')
        assert '下拉框 频率' in inspected and '复选框 禁用' not in inspected
        before=ui('state')
        assert ui('select','','pick')['text']=='频率 | 每周'
        assert ui('check','','pick')['text']=='提醒 | 选中'
        assert ui('select','保留原草稿','pickCancel')['text']=='保留原草稿'
        assert ui('state')==before
        print('PASS local two-step picker, explicit option discovery, cancel and no mutation',flush=True)
        for op,args in [('check','提醒 | 切换'),('check','提醒 | 选中 | 取消'),('check','混合 | 选中'),
                        ('check','缺失 | 取消'),('check','禁用 | 选中'),('select','可输入 | 乙'),
                        ('select','频率 | 每'),('select','频率 | 每\u202e周')]:
            denied=ui(op,args)
            assert not denied['prompt'] and not denied['text'].startswith('/tools'),denied
        assert ui('state')['confirmations']==0
        cancelled=ui('check','提醒 | 选中','cancel')
        assert cancelled['prompt'] and not cancelled['text'] and not cancelled['state']['flag']
        direct=ui('check','提醒 | 选中','run',picture='check')
        assert '已更改并核对' in direct['text'] and direct['state']['flag']
        same=ui('check','提醒 | 选中','run')
        assert '未重复' in same['text'] and same['state']['toggles']==1
        chosen=ui('select','频率 | 每周','run',picture='select')
        assert '已更改并核对' in chosen['text'] and chosen['state']['index']==2
        print('PASS Window form, private option, invalid input, mixed, disabled, editable, cancel, direct and no-op',flush=True)
        token=grant(ui,'check','提醒 | 取消')
        host(root,'设置勾选 '+token,'已更改并核对')
        host(root,'设置勾选 '+token,'不存在或已用过')
        assert not ui('state')['flag']
        host(root,'下拉选择 '+grant(ui,'select','频率 | 每天'),'已更改并核对')
        assert ui('state')['index']==1
        print('PASS real Pet check, select and one-use replay denial',flush=True)
        snapshots=[ui('state')]
        with connect(root,permissions,MAPLE) as api:
            assert {item['id'] for item in api('list')['tools']}==set(permissions)
            tickets=[grant(ui,'check','提醒 | 选中',MAPLE),grant(ui,'select','频率 | 每周',MAPLE)]
            for op,ticket in zip(['check','select'],tickets):
                data=call(api,op,ticket)
                assert data['ok'] and data['data']==dict(changed=True,verified=True,submitted=False),data
                assert not call(api,op,ticket)['ok']
                snapshots.append(ui('state'))
            same=call(api,'select',grant(ui,'select','频率 | 每周',MAPLE))
            assert same['data']==dict(changed=False,verified=True,submitted=False),same
            wrong=call(api,'select',grant(ui,'check','提醒 | 取消',MAPLE))
            assert not wrong['ok'] and '动作不符' in wrong['error']['message']
            cross=call(api,'check',grant(ui,'check','提醒 | 取消'))
            assert not cross['ok'] and '范围不匹配' in cross['error']['message']
            snapshots.append(ui('state'))
            assert [(s['toggles'],s['changes'],s['flag'],s['index']) for s in snapshots]==[
                (2,2,False,1),(3,2,True,1),(3,3,True,2),(3,3,True,2)],snapshots
            assert api('call',tool='window.select',input=dict(ticket=tickets[0],args='extra'))['error']['code']=='invalid_request'
        print('PASS packaged JSONL verified output, idempotency, role binding, ticket swap and payload rejection',flush=True)

    with sample(root) as ui,connect(root,permissions,WHALE) as api:
        def stale(op,args,mutation,**params):
            ticket=grant(ui,op,args)
            before=ui(mutation,**params)
            result=call(api,op,ticket)
            assert not result['ok'] and result['error']['code']=='tool_error',result
            assert ui('state')==before,mutation
        stale('check','提醒 | 选中','replace')
        stale('check','提醒 | 选中','duplicate')
        ui('unique')
        stale('select','频率 | 每周','change',index='1')
        stale('select','频率 | 每周','alter')
        stale('select','频率 | 每周','twice')
        assert not ui('select','频率 | 每周')['prompt']
        stale('check','提醒 | 选中','rename')
        print('PASS control replacement, duplicate name, current value, list change, duplicate option and stale title rejected',flush=True)

    with sample(root) as ui,ThreadPoolExecutor(max_workers=2) as pool:
        def submit(ticket):
            with connect(root,permissions,WHALE) as api:
                return call(api,'check',ticket)
        for desired in [True,False]:
            args='提醒 | '+('选中' if desired else '取消')
            first=grant(ui,'check',args)
            second=grant(ui,'check',args) if desired else first
            outcomes=list(pool.map(submit,[first,second]))
            assert sum(r['ok'] for r in outcomes)==1,outcomes
            assert ui('state')['flag']==desired and ui('state')['toggles']==(1 if desired else 2)
        print('PASS two concurrent clients, distinct grants and shared one-use grant each change state once',flush=True)
    with sample(root) as ui,connect(root,permissions,WHALE) as api:
        ui('rewrite')
        result=call(api,'select',grant(ui,'select','频率 | 每周'))
        assert not result['ok'] and result['error']['code']=='unverified',result
        assert ui('state')['changes']==2 and ui('state')['index']==0
        ui('restore')
        failed=host(root,'设置勾选 '+grant(ui,'check','提醒 | 选中'),'无法核对最终状态')
        assert '未执行' not in failed and ui('state')['toggles']==2 and not ui('state')['flag']
        print('PASS immediate and delayed application rewrites flagged as uncertain on both paths, no automatic retries or submit',flush=True)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with tempfile.TemporaryDirectory(prefix='servant-choices-') as directory:
        exercise(Path(directory))
