"""Play through the installed, isolated extension. Only P1 receives test input."""
import ctypes as win
import json,os,re,sqlite3,subprocess,sys,time
from pathlib import Path
from play_session import Session

exe=Path(sys.argv[1])
out=Path(sys.argv[2])
out.mkdir(parents=True,exist_ok=True)
actor='whale/fixture'
def command(text,scope=actor):
    s=Session(scope,exe)
    try:
        m=s.call(text)['notice']
        print(text,m,flush=True)
        return m
    finally:s.close()

def controls(s):
    user=win.windll.user32
    user.FindWindowW.restype=win.c_void_p
    hwnd=win.c_void_p(user.FindWindowW('Servant-dafeiyu',None))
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
    def tap(key):
        send(key,True)
        send(key,False)
    return tap

def launch(scope=actor):
    s=Session(scope,exe)
    s.call('陪我玩大肥鱼')
    msg=s.wait('路线')
    print(scope,msg,flush=True)
    return s,msg

def scene(s,word):
    time.sleep(.12)
    s.call('战场感知')
    return s.wait(word)

assert '已采用' in command('训练游戏 大肥鱼')
assert '已回退' in command('回退训练 大肥鱼')
assert '已采用' in command('自迭代游戏 大肥鱼')
assert '保留原策略' in command('自迭代游戏 大肥鱼')
if '--learning' in sys.argv:
    from learning_evidence import check
    check(actor, 'dafeiyu', 15, 10)
assert '开启' in command('开启陪玩学习')
for run in range(2):
    s,msg=launch()
    try:
        assert '默认' in msg
        tap=controls(s)
        if run==0 and '--assist' in sys.argv:
            tap(72)
            step=scene(s,'手动')
            assert '路线 RRRRRR' in step and 'RRRRRRR' not in step,step
            tap(90)
            undo=scene(s,'手动')
            assert '路线 RRRRRRR' in undo,undo
            print('PASS one step and undo',flush=True)
        else:tap(113)
        for key in [38,40,39]:
            tap(key)
            time.sleep(.13)
        manual=scene(s,'手动')
        assert '路线 RRRRRR' in manual,manual
        tap(113)
        winmsg=s.wait('协作通关')
        assert '玩家 3 步' in winmsg,winmsg
        print(winmsg,flush=True)
    finally:s.close()
assert '2 局' in command('陪玩习惯')
if '--learning' in sys.argv:
    assert '大肥鱼' in command('学习报告')
    report=command('学习报告 大肥鱼')
    assert '近局记录 2/2 胜' in report and '保留原策略' in report and '已采用' in report,report
s,msg=launch()
paths=[]
try:
    assert '默认' not in msg
    tap=controls(s)
    for i in range(5):
        if i:
            tap(49+i)
            msg=scene(s,'关卡 '+str(i+1))
        paths.append(re.search(r'路线 ([RLUD]+)',msg)[1])
        print(i+1,msg,flush=True)
finally:s.close()
for owner in ['maple/fixture','whale/other']:
    assert 'dafeiyu' not in command('陪玩习惯',owner)
    if '--learning' in sys.argv:
        empty=command('学习报告 大肥鱼',owner)
        assert '尚无有效对局' in empty and '暂无训练记录' in empty,empty
    s,msg=launch(owner)
    try:assert '默认' in msg and '探索 135 ' in msg,msg
    finally:s.close()
command('关闭陪玩学习')
if '--learning' in sys.argv:
    paused=command('学习报告 大肥鱼')
    assert '已停用' in paused and '近局记录 2/2 胜' in paused,paused
    print('PASS scoped driver report and pause',flush=True)
s,msg=launch()
try:assert '默认' in msg
finally:s.close()
if '--retain-fixture' in sys.argv:
    assert '2 局' in command('开启陪玩学习')
else:
    command('忘记陪玩习惯')
    assert 'dafeiyu' not in command('陪玩习惯')
(out/'routes.json').write_text(json.dumps(paths))
print('PASS takeover, replan, partner win, persistence, isolation, revoke', 'retained fixture' if '--retain-fixture' in sys.argv else 'forget')
