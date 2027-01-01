"""Window.plan acceptance on an isolated private WinForms sample only."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import subprocess
from pathlib import Path
import tempfile
import time

from choices import BASE, MAPLE, WHALE, call, connect, grant, host, install, sample

PLAN = '填写 | 姓名 | 小鲸；勾选 | 提醒 | 选中；选择 | 频率 | 每周'
BACK = '选择|频率|每天；填写|姓名|小枫；勾选|提醒|取消'
TAIL = '；填写|城市|杭州'
PERMISSION = ['window.plan']


def counts(ui):
    state = ui('state')
    return state['edits'], state['toggles'], state['changes']


def exercise(root):
    install(root)
    with sample(root) as ui:
        before = ui('state')
        assert ui('plan', '', 'edit', picture='editor')['text'] == PLAN
        assert ui('plan', PLAN, 'editCancel')['text'] == PLAN
        assert ui('state') == before
        print('PASS native editor, read names only, nested picker, replace, move, remove and cancel',flush=True)
        for invalid in ('', '填写|姓名|', '填写|姓名|a；', '填写|姓名|a；填写|姓名|b', '勾选|提醒|切换',
                        '点击|提交|提交', '填写|密钥|a', '填写|只读|a', '选择|频率|每', '勾选|混合|取消',
                        '选择|可输入|甲', '填写|姓名|a\u202eb', '填写|姓名|b\u2028c','填写|姓名|'+'x'*81,
                        '；'.join('填写|字段%d|a' % i for i in range(7))):
            rejected = ui('plan',invalid)
            assert not rejected['prompt'] and not rejected['text'].startswith('/tools'), rejected
        for actor in ('','desktop','test\u202evalue',' ' + MAPLE):
            assert '限定档案' in ui('plan',PLAN,actor=actor)['text']
        assert ui('state') == before
        cancelled = ui('plan',PLAN,'cancel')
        assert '已有内容' in cancelled['prompt'] and not cancelled['text']
        assert counts(ui) == (0,0,0)
        direct = ui('plan',PLAN,'run',picture='plan')
        assert '更改 3 项' in direct['text'] and direct['state']['whale'] and direct['state']['index']==2, direct
        again = ui('plan',PLAN,'run')
        assert '跳过 3 项' in again['text'] and again['prompt'].count('跳过') == 3
        assert counts(ui) == (1,1,1)
        print('PASS invalid steps, password, read-only, mixed, scope required, confirmation, direct and skip',flush=True)
        actor = json.loads(host(root,'当前范围','Some(').strip().split('Some(',1)[1].removesuffix(')'))
        ticket = grant(ui, 'plan', BACK,actor)
        host(root, '组合填表 '+ticket,'更改 3 项')
        host(root, '组合填表 '+ticket,'不存在或已用过')
        assert counts(ui)==(2,2,2) and ui('state')['maple'],ui('state')
        print('PASS Pet current scope, three mixed operations and one-use replay denial',flush=True)
        with connect(root,PERMISSION,MAPLE) as api:
            assert [t['id'] for t in api('list')['tools']]==PERMISSION
            assert api('call',tool='window.plan',input=dict(ticket=ticket,args=PLAN))['error']['code']=='invalid_request'
            for wrong in (WHALE,'maple/elsewhere'):
                denied = call(api,'plan',grant(ui,'plan',PLAN,wrong))
                assert '范围不匹配' in denied['error']['message'],denied
            denied = call(api,'plan',grant(ui,'check','提醒|选中',MAPLE))
            assert '动作不符' in denied['error']['message']
            assert counts(ui)==(2,2,2)
            outcome = call(api,'plan',grant(ui,'plan',PLAN+TAIL,MAPLE))
            assert outcome['data']==dict(verified=4,changed=4,steps=['changed']*4,submitted=False),outcome
            outcome = call(api,'plan',grant(ui,'plan',BACK+TAIL,MAPLE))
            assert outcome['data']==dict(verified=4,changed=3,steps=['changed']*3+['unchanged'],submitted=False),outcome
            assert '小枫' not in str(outcome) and '姓名' not in str(outcome)
            assert counts(ui)==(5,4,4) and ui('state')['town']
        print('PASS packaged JSONL role, project, action binding, verified per-step statuses, no field values',flush=True)
    with sample(root) as ui,connect(root,PERMISSION,WHALE) as api:
        for mutation in ('edit','alter','replace','duplicate','lock'):
            ticket = grant(ui,'plan',PLAN)
            before = ui(mutation)
            response = call(api,'plan',ticket)
            assert response['error']['code']=='tool_error' and '未开始 3 步' in response['error']['message'],response
            progress = response['error']['progress']
            assert progress['completed']==progress['attempted']==0 and progress['unstarted']==progress['total']==3
            assert ui('state') == before
            if mutation=='duplicate':
                ui('unique')
    with sample(root) as ui,connect(root,PERMISSION,WHALE) as api:
        ticket = grant(ui,'plan',PLAN)
        before = ui('duplicateText')
        assert '未开始 3 步' in call(api,'plan',ticket)['error']['message'] and ui('state')==before
        print('PASS text, options, replacement, duplicate, read-only conflicts block every write',flush=True)
    for mutation,expected,step in [('link',(1,0,1),3),('rewind',(2,1,0),1),('disable',(1,1,0),4),
                                    ('restore',(1,2,0),2),('rewrite',(1,1,2),3)]:
        with sample(root) as ui,connect(root,PERMISSION,WHALE) as api:
            ui(mutation)
            ticket = grant(ui,'plan',PLAN+TAIL)
            response = call(api,'plan',ticket)
            assert response['error']['code']=='unverified',response
            assert '第 %d 步无法核对'%step in response['error']['message'],response
            attempted = 1 if mutation=='link' else 3 if mutation=='rewrite' else 2
            assert response['error']['progress']==dict(total=4,conflict=step,completed=attempted-1,
                                                       attempted=attempted,unstarted=4-attempted),response
            assert not call(api,'plan',ticket)['ok']
            assert counts(ui)==expected and not ui('state')['town'],(mutation,ui('state'))
    print('PASS implicit target change, earlier rewrite, disabled suffix and delayed response stop without resubmitting',flush=True)
    with sample(root) as ui:
        ui('rewind')
        exe=root/'tools/dist/servant-tools.exe'
        config=dict(executable=str(exe),sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),
                    scope=MAPLE,plan=grant(ui,'plan',PLAN,MAPLE))
        subprocess.run(['node',BASE/'tools/plan-client.mjs'],input=json.dumps(config).encode(),check=True,timeout=18)
        assert counts(ui)==(2,1,0)
    with sample(root) as ui,connect(root,PERMISSION,WHALE) as api:
        six=PLAN+TAIL+'；勾选|另一个|选中；填写|主题|周会'
        token=grant(ui,'plan',six)
        start=time.monotonic()
        response=call(api,'plan',token)
        assert response['ok'] and response['data']==dict(verified=6,changed=6,steps=['changed']*6,submitted=False),response
        print('PASS six distinct controls in one scoped plan, %.2fs' % (time.monotonic()-start),flush=True)
    with sample(root) as ui, ThreadPoolExecutor(max_workers=2) as pool:
        tickets = [grant(ui,'plan',PLAN),grant(ui,'plan',PLAN)]
        def run(ticket):
            with connect(root,PERMISSION,WHALE) as api:
                return call(api,'plan',ticket)
        results = list(pool.map(run,tickets))
        assert sum(r['ok'] for r in results)==1 and counts(ui)==(1,1,1),results
        assert not list((root/'HaiyuePet/tools/once').glob('*.once'))
        print('PASS concurrent reviews, exactly one execution, no remaining tickets',flush=True)


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with tempfile.TemporaryDirectory(prefix='servant-plans-') as directory:
        exercise(Path(directory))
