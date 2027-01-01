"""Drive only this session's AppContainer window. No system-wide input."""
import ctypes as win
import json, re, sqlite3, subprocess, sys, time
from pathlib import Path
from play_session import Session
import os

actor='whale/fixture'
exe=Path(sys.argv[1])
game='谷外之光'
def command(text):
    s=Session(actor,exe)
    try:
        message=s.call(text+' '+game)['notice']
        print(message,flush=True)
        return message
    finally:s.close()

def guide():
    s=Session(actor,exe)
    try:
        s.call('陪我玩'+game)
        s.wait('已载入训练策略')
        s.call('手动接管')
        user=win.windll.user32
        user.FindWindowW.restype=win.c_void_p
        hwnd=win.c_void_p(user.FindWindowW('Servant-valley-of-light',None))
        pid=win.c_ulong()
        user.GetWindowThreadProcessId(hwnd,win.byref(pid))
        assert hwnd.value and pid.value
        parent=subprocess.check_output(['pwsh','-NoProfile','-Command',
            '(Get-CimInstance Win32_Process -Filter "ProcessId='+str(pid.value)+'").ParentProcessId'])
        assert int(parent)==s.child.pid
        for _ in range(12):
            s.call('战场感知')
            msg=s.wait('建议 ')
            key=re.search(r'建议 (SPACE|[QEAD])',msg).group(1)
            print(key,flush=True)
            if input()!='ok':raise RuntimeError('Original game rejected move')
            owner=win.c_ulong()
            user.GetWindowThreadProcessId(hwnd,win.byref(owner))
            assert owner.value==pid.value and s.child.poll() is None
            assert user.PostMessageW(hwnd,0x100,32 if key=='SPACE' else ord(key),0)
            if key=='SPACE':
                s.wait('抵达光门')
                print('done',flush=True)
                return
            time.sleep(.16)
        raise RuntimeError('Action limit exceeded')
    finally:s.close()

def check():
    assert '已采用' in command('训练游戏')
    assert '已回退' in command('回退训练')
    result=command('自迭代游戏')
    assert result.count('已采用')>=2 and '保留原策略' in result
    assert '保留原策略' in command('自迭代游戏')
    db=sqlite3.connect(Path(os.environ['LOCALAPPDATA'])/'HaiyuePet/adapters/skills.sqlite3')
    rows=db.execute('SELECT before,after,control,held,status FROM driver_trials WHERE actor=? ORDER BY id',(actor,)).fetchall()
    assert rows[0][-1]=='reverted' and rows[1][-1]=='rollback'
    assert all(a<b and c<d for a,b,c,d,status in rows if status=='accepted')
    print('PASS trial ledger',rows,flush=True)
    for scope in ('maple/fixture','whale/other',actor):
        s=Session(scope,exe)
        try:
            s.call('陪我玩'+game)
            print(scope,s.wait('已载入训练策略' if scope==actor else '基础策略'),flush=True)
            if scope==actor:
                for _ in range(360):
                    time.sleep(.05)
                    msg=s.call().get('notice') or ''
                    if '抵达光门' in msg:
                        print('PASS autonomous',msg,flush=True)
                        break
                else: raise RuntimeError('Driver did not complete')
        finally:s.close()
if sys.argv[2:] == ['--guide']: guide()
else: check()
