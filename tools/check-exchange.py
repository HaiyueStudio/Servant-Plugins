"""Isolated native co-play -> explicit offer -> independent Office verification."""
import csv, hashlib, json, os, re, shutil, sqlite3, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile
from play_session import Session

base = Path(__file__).resolve().parents[1]
tools = base / 'capabilities/toolbox'
sys.path[:0] = [str(tools / name) for name in ('tools','target/qa','target/readers')]
from tool_api import artifact, connect, finish, invoke, key, start
from openpyxl import load_workbook
from openpyxl.chart import BarChart, LineChart

def ps(module,name,*args):
    subprocess.run(['pwsh','-NoProfile','-File',root/module/'tools'/(name+'.ps1'),*args],check=True,timeout=40)

def install():
    catalog=base/'dist/catalog.json'
    entries=json.loads(catalog.read_text('utf-8-sig'))['plugins']
    for name in ('play','tools'):
        item,=[e for e in entries if e['id']==name]
        archive=catalog.parent/item['file']
        assert hashlib.sha256(archive.read_bytes()).hexdigest()==item['sha256'].lower()
        with ZipFile(archive) as z:
            z.extractall(root)
        ps(name,'register','Install')
    ps('play','adapters','Connect','-Catalog',catalog,'-Sha256',hashlib.sha256(catalog.read_bytes()).hexdigest())

def cmd(scope,text):
    session=Session(scope,broker)
    try:
        return session.call(text)['notice']
    finally:
        session.close()

def native(module,text):
    return subprocess.check_output([host,'--extension-test',module,text],encoding='utf-8',timeout=20)

def code(text):
    match=re.search(r'/tools 接收图表 ([A-F0-9]{32})',text)
    assert match,text[:90]
    path,=(profile/'tools/once/charts').glob('*/'+match[1]+'.once')
    raw=path.read_bytes()
    assert raw.startswith(b'STG\x02') and b'columnchart' not in raw and b'linechart' not in raw
    return match[1]

def consume(ticket,scope,deny=False):
    with connect(root,['office.receivechart'],scope) as api:
        if deny:
            reply=finish(api,start(api,'office.receivechart',ticket=ticket))
            assert not reply['ok'] and ticket not in str(reply)
            return
        result=invoke(api,'office.receivechart',ticket=ticket)
        assert result['categories']>=2 and result['series'] in (1,2)
        return artifact(root,result,scope)

def read(path,title,cls):
    with ZipFile(path) as z:
        xml=''.join(z.read(name).decode('utf-8-sig') for name in z.namelist())
        for term in ('whale/fixture','maple/fixture','params','baseline','candidate','TargetMode="External"'):
            assert term not in xml
    ws=load_workbook(path).active
    chart,=ws._charts
    assert type(chart) is cls and title in chart.title.tx.rich.p[0].r[0].t
    assert all(cell.data_type!='f' for row in ws for cell in row)
    for col,series in enumerate(chart.series,2):
        assert [p.v for p in series.val.numRef.numCache.pt]==[ws.cell(i,col).value for i in range(2,ws.max_row+1)]
    return list(ws.values)

def chart(scope,title,slug,expected,size):
    assert '图表' in cmd(scope,'复盘帮助')
    other=('maple' if scope.startswith('whale') else 'whale')+'/fixture'
    for owner in [other,scope.split('/')[0]+'/different']:
        assert '缺少' in cmd(owner,'实战图 '+title)
        assert '没有该次评测' in cmd(owner,'评测图 '+title)
        token=code(cmd(scope,'评测图 '+title))
        consume(token,owner,True)
        assert '0 份' in cmd(owner,'撤销图表草稿')
        assert '1 份' in cmd(scope,'撤销图表草稿')
        consume(token,scope,True)
    assert '2 至 12' in cmd(scope,'实战图 '+title+' 13')
    assert '1 至 6' in cmd(scope,'评测图 '+title+' 0')
    assert '请缩小' in cmd(scope,'实战图 '+title+' 12')
    with closing(sqlite3.connect(profile/'play/profiles.sqlite3')) as db:
        rows=db.execute('SELECT round_no,won,samples,measured,applied FROM pace_recent WHERE scope=? AND driver=? ORDER BY round_no',(scope,slug)).fetchall()
    assert len(rows)==expected,rows
    with closing(sqlite3.connect(profile/'adapters/skills.sqlite3')) as db:
        score=db.execute("SELECT before,after,control,held,fit_n,held_n FROM driver_trials t JOIN driver_evidence e ON e.trial=t.id WHERE actor=? AND driver=? ORDER BY t.id DESC LIMIT 1 OFFSET 1",(scope,'adapter.'+slug)).fetchone()
    assert score[4:]==size
    ticket=code(cmd(scope,'实战图 '+title))
    saved=consume(ticket,scope)
    data=read(saved,title,LineChart)
    with connect(root,['office.recent','office.locate'],scope) as api:
        row=invoke(api,'office.recent',format='xlsx')['items'][0]
        assert row['id']==saved.stem[-10:] and row['bytes']==saved.stat().st_size
        check=invoke(api,'office.locate',id=row['id'])
        assert artifact(root,check,scope)==saved
        assert check['sha256'].lower()==hashlib.sha256(saved.read_bytes()).hexdigest()
    with connect(root,['office.recent'],other) as api:
        assert row not in invoke(api,'office.recent',format='xlsx')['items']
    print('PASS',title,'recent chart in correct scope with matching digest and path',flush=True)
    consume(ticket,scope,True)
    assert len(data)==expected+1
    for (label,pace),(idx,won,n,observed,applied) in zip(data[1:],rows):
        start='默认' if applied is None else '下发'+str(applied)
        assert label==f"第{idx}局·{'胜' if won else '负'}·{start}·{n}次采样" and pace==observed
    bars=read(consume(code(cmd(scope,'评测图 '+title+' 2')),scope),title,BarChart)
    for j,term in enumerate(['对照','留出']):
        name,left,right=bars[j+1]
        assert name.startswith(term+' '+str(size[j])+'局')
        for k,value in enumerate([left,right]):
            assert abs(value-score[j*2+k]/size[j])<=0.000051
    for command,source in [('导出实战 '+title+' 2',data[-2:]),('导出评测 '+title+' 2',bars[1:])]:
        path=Path(cmd(scope,command).splitlines()[-1])
        assert path.parent==profile/'play/exports'/key(scope)
        with path.open(encoding='utf-8-sig',newline='') as f:
            actual=list(csv.reader(f))
        assert len(actual)==len(source)+1 and all(not c.startswith(('=','+','@')) for row in actual for c in row)
        for row,ref in zip(actual[1:],source):
            assert row[0]==ref[0] and list(map(float,row[1:]))==list(ref[1:])
    if scope=='whale/fixture':
        token=code(native('play','实战图 '+title+' 2'))
        output=profile/'tools/output'/key(scope)
        before=set(output.glob('*.xlsx'))
        answer=native('tools','接收图表 '+token)
        assert '已生成' in answer and token not in answer
        new,=set(output.glob('*.xlsx'))-before
        assert read(new,title,LineChart)[1:]==data[-2:]
        print('PASS explicit native host handoff and isolated output')
    pending=code(cmd(scope,'实战图 '+title))
    assert '1 份' in cmd(scope,'忘记陪玩习惯')
    consume(pending,scope,True)
    assert '缺少' in cmd(scope,'实战图 '+title)
    assert path.is_file() and not list((profile/'tools/once').rglob('*.once'))
    print('PASS',title,'real rounds',expected,'paired trial',size,'chart cells, caches, CSV, scope and replay protection')

def exercise_mailbox():
    # No need to launch a game to test a contention race. Use the actual packaged
    # trainer and two fresh JSONL peers, each with only one granted operation.
    ps('play','adapters','Install','dafeiyu')
    owner='maple/mailbox'
    other='maple/other'
    assert '已采用' in cmd(owner,'训练游戏 大肥鱼')
    assert '已采用' in cmd(other,'训练游戏 大肥鱼')
    folder=profile/'tools/once/charts'/key(owner)
    first=code(cmd(owner,'评测图 大肥鱼'))
    untouched=code(cmd(other,'评测图 大肥鱼'))
    with connect(root,['office.extract'],owner) as api:
        assert not finish(api,start(api,'office.extract',ticket=first))['ok']
    def attempt():
        with connect(root,['office.receivechart'],owner) as api:
            return finish(api,start(api,'office.receivechart',ticket=first))
    with ThreadPoolExecutor(max_workers=2) as pool:
        replies=list(pool.map(lambda _:attempt(),range(2)))
    assert sum(bool(r['ok']) for r in replies)==1
    assert len(list((profile/'tools/output'/key(owner)).glob('*.xlsx')))==1
    live=code(cmd(owner,'评测图 大肥鱼'))
    original=folder/(live+'.once')
    copied=folder/('A'*32+'.once')
    shutil.copyfile(original,copied)
    consume('A'*32,owner,True)
    assert not copied.exists() and original.exists()
    aged=time.time()-240
    os.utime(original,(aged,aged))
    stale=folder/'operator-note.once'
    stale.write_bytes(b'not an offer')
    for count in range(32):
        (folder/(f'{count:032X}.once')).write_bytes(b'invalid')
    assert '过多' in cmd(owner,'评测图 大肥鱼')
    assert not original.exists()
    assert '32 份' in cmd(owner,'撤销图表草稿')
    assert stale.read_bytes()==b'not an offer'
    assert consume(untouched,other).exists()
    ps('play','adapters','Uninstall','dafeiyu')
    print('PASS simultaneous redemption, operation and name binding, scoped cleanup, bounded backlog, preserved neighbor')

def main():
    install()
    if '--drift' in sys.argv:
        from pace_session import exercise
        ps('play','adapters','Install','tide-rescue')
        exercise(root,profile,base/'dist',broker,native,'--upgrade' in sys.argv)
        ps('play','adapters','Uninstall','tide-rescue')
        for plugin in ('play','tools'):
            ps(plugin,'register','Uninstall')
        return
    if '--tide' in sys.argv:
        from tide_session import exercise, lifecycle
        if '--upgrade' in sys.argv:
            lifecycle(ps,root,base/'dist',broker,cmd)
        else:
            ps('play','adapters','Install','tide-rescue')
        exercise(broker,profile,cmd,chart)
        ps('play','adapters','Uninstall','tide-rescue')
        for plugin in ('play','tools'):
            ps(plugin,'register','Uninstall')
        return
    if '--offers-only' in sys.argv:
        exercise_mailbox()
        for plugin in ('play','tools'):
            ps(plugin,'register','Uninstall')
        return
    for title,slug,scope,script,extra,n,groups in [
        ('大肥鱼','dafeiyu','whale/fixture','check-grid.py',['--assist'],2,(15,10)),
        ('鲸屿制造','whale-maker','maple/fixture','check-runner.py',['--maple'],5,(6,41))]:
        ps('play','adapters','Install',slug)
        subprocess.run([sys.executable,'-B','-X','utf8',base/'tools'/script,broker,root/slug,'--learning','--retain-fixture',*extra],check=True,timeout=210)
        chart(scope,title,slug,n,groups)
        ps('play','adapters','Uninstall',slug)
    for name in ('play','tools'):
        ps(name,'register','Uninstall')

if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with TemporaryDirectory(prefix='servant-chart-') as tmp:
        root=Path(tmp)
        profile=root/'HaiyuePet'
        os.environ.update(LOCALAPPDATA=tmp,WEBVIEW2_USER_DATA_FOLDER=tmp+'/webview')
        broker=root/'play/dist/servant-play.exe'
        host=root/'HaiyuePet.exe'
        shutil.copyfile(base.parent/'Servant/target/release/haiyue-pet.exe',host)
        main()
