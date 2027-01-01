"""Play through the installed, isolated extension. Only P1 receives test input."""
import ctypes as win
import json,os,re,sqlite3,subprocess,sys,time
from pathlib import Path
from play_session import Session

exe=Path(sys.argv[1])
out=Path(sys.argv[2])
out.mkdir(parents=True,exist_ok=True)
actor='maple/fixture' if '--maple' in sys.argv else 'whale/fixture'
def request(cmd):
    s=Session(actor,exe)
    try:
        message=s.call(cmd+' 鲸屿制造' if '游戏' in cmd or cmd in ('回退训练','学习报告') else cmd)['notice']
        print(message,flush=True)
        return message
    finally:s.close()

def launch(scope,trained,pace=None):
    s=Session(scope,exe)
    s.call('陪我玩鲸屿制造')
    msg=s.wait('已载入训练策略' if trained else '基础策略')
    print(scope,msg,flush=True)
    assert '触旗 47 帧' in msg
    if '--learning' in sys.argv:
        assert ('节奏' not in msg if pace is None else f'节奏 {pace}' in msg), msg
    return s,[int(x) for x in re.search(r'跳跃 (\d+) / (\d+) / (\d+) 帧',msg).groups()]

def play(s,mode='explore'):
    user=win.windll.user32
    user.FindWindowW.restype=win.c_void_p
    hwnd=win.c_void_p(user.FindWindowW('Servant-whale-maker',None))
    pid=win.c_ulong()
    user.GetWindowThreadProcessId(hwnd,win.byref(pid))
    assert hwnd.value and pid.value
    parent=subprocess.check_output(['pwsh','-NoProfile','-Command',
        '(Get-CimInstance Win32_Process -Filter "ProcessId='+str(pid.value)+'").ParentProcessId'])
    assert int(parent)==s.child.pid
    def send(vk,down):
        owner=win.c_ulong()
        user.GetWindowThreadProcessId(hwnd,win.byref(owner))
        assert owner.value==pid.value and s.child.poll() is None
        assert user.PostMessageW(hwnd,0x100 if down else 0x101,vk,0)
    if mode in ('fall','manual'):
        if mode=='manual':
            for _ in range(2):
                send(113,True)
                send(113,False)
        send(68,True)
        try:
            print('PASS controlled miss',mode,s.wait('落水'),flush=True)
        finally:
            send(68,False)
        return
    if mode=='explore' and '--explore' in sys.argv:
        results={}
        for seed in range(1,65):
            send(78,True)
            send(78,False)
            if seed in (1,17,43,64):
                time.sleep(.17)
                s.call('战场感知')
                status=s.wait('探索 '+str(seed))
                results[seed]=[int(v) for v in re.search(r'跳跃 (\d+) / (\d+) / (\d+) 帧',status).groups()]
        send(78,True)
        send(78,False)
        time.sleep(.2)
        s.call('战场感知')
        msg=s.wait('已载入训练策略')
        assert '探索' not in msg,msg
        (out/'explored.json').write_text(json.dumps(results))
        print('PASS installed navigation',results,flush=True)
    # P1 only. The installed driver runs P2 and computes both collisions.
    send(68,True)
    start=time.monotonic()
    events=[(t+j*.83,j==0) for t in (1.36,3.72,6.08,8.06) for j in range(2)]
    while time.monotonic()-start<14:
        elapsed=time.monotonic()-start
        while events and events[0][0]<=elapsed:
            send(32,events.pop(0)[1])
        msg=s.call().get('notice') or ''
        if '落水' in msg:raise RuntimeError(msg)
        if '双人抵达' in msg:
            assert not any(down for _,down in events) and '跳跃 4 次' in msg,(events,msg)
            send(32,False)
            send(68,False)
            print('PASS native co-op',msg,flush=True)
            return
        time.sleep(.02)
    raise RuntimeError('co-op timed out')
s,baseline=launch(actor,False)
s.close()
assert '已采用' in request('训练游戏')
assert '已回退' in request('回退训练')
s,restored=launch(actor,False)
s.close()
assert restored==baseline
assert request('自迭代游戏').count('已采用')>=2
assert '保留原策略' in request('自迭代游戏')
for scope in ['whale/fixture' if actor.startswith('maple/') else 'maple/fixture',actor.split('/')[0]+'/other']:
    s,untouched=launch(scope,False)
    s.close()
    assert untouched==baseline
if '--learning' in sys.argv:
    from learning_evidence import check
    check(actor, 'whale-maker', 6, 41)
    first=request('学习报告')
    assert all(x in first for x in ['对照 6 局','留出 41 局','已采用','保留原策略','尚无有效对局']),first
    assert '开启' in request('开启陪玩学习')
s,trained=launch(actor,True)
try:
    assert trained!=baseline
    db=sqlite3.connect(Path(os.environ['LOCALAPPDATA'])/'HaiyuePet/adapters/skills.sqlite3')
    rows=db.execute("SELECT before,after,control,held,status FROM driver_trials WHERE actor=? AND driver=? ORDER BY id",(actor,'adapter.whale-maker')).fetchall()
    assert rows[0][-1]=='reverted' and rows[1][-1]=='rollback' and rows[-1][-1]=='rejected'
    assert all(a<b and c<d for a,b,c,d,status in rows if status=='accepted')
    (out/'policy.json').write_text(json.dumps(dict(baseline=baseline,trained=trained,trials=rows),indent=2))
    play(s)
finally:s.close()

if '--learning' in sys.argv:
    def attempt(mode, pace):
        s,_=launch(actor,True,pace)
        try:
            play(s,mode)
        finally:
            s.close()
        return request('陪玩习惯')

    assert '1 局' in request('陪玩习惯')
    assert '2 局' in attempt('win',None)
    assert '2 局' in attempt('manual',100)
    assert '3 局' in attempt('fall',100)
    declined=attempt('fall',100)
    assert '4 局' in declined and '恢复默认' in declined and '56%' in declined
    report=request('学习报告')
    assert all(x in report for x in ['加权趋势 56%','恢复默认','近局记录 2/4 胜','个性化 0/2 胜','默认 2/2 胜','开局下发 100']),report
    recovered=attempt('win',None)
    assert '5 局' in recovered and '可用于新局' in recovered and '67%' in recovered
    report=request('学习报告')
    assert all(x in report for x in ['加权趋势 67%','可用于新局','近局记录 3/5 胜','开局下发 默认']),report
    s,_=launch(actor,True,100)
    s.close()
    if '--retain-fixture' in sys.argv:
        print('PASS scoped report, measured vs sent pace, decline, recovery and retained fixture',flush=True)
    else:
        request('忘记陪玩习惯')
        erased=request('学习报告')
        assert '尚无有效对局' in erased and '近局记录' not in erased and '对照 6 局' in erased,erased
        print('PASS scoped report, measured vs sent pace, decline, recovery and deletion',flush=True)
        assert 'whale-maker' not in request('陪玩习惯')
        s,_=launch(actor,True)
        s.close()
        print('PASS cooperation learning, manual override, fallback, recovery and erasure')
