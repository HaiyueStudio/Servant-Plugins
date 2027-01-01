"""Run a full native driver round in a disposable profile. No input is sent to the desktop."""
import ctypes as win
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile

root = Path(__file__).resolve().parents[1]
dist = root/'dist'
profile = Path(tempfile.mkdtemp(prefix='servant-round-'))
os.environ['LOCALAPPDATA'] = str(profile)
catalog = json.loads((dist/'catalog.json').read_bytes())
play = next(p for p in catalog['plugins'] if p['id']=='play')
package = dist/play['file']
if sha256(package.read_bytes()).hexdigest() != play['sha256']:
    raise RuntimeError('Wrong extension digest')
with ZipFile(package) as archive:
    archive.extractall(profile)
exe = profile/'play/dist/servant-play.exe'
mgr = profile/'play/tools/adapters.ps1'
def manage(*args):
    subprocess.run(['pwsh','-NoProfile','-File',mgr,*args],check=True)
manage('Connect','-Catalog',dist/'catalog.json','-Sha256',sha256((dist/'catalog.json').read_bytes()).hexdigest())
manage('Install','tide-rescue')
from play_session import Session
user=win.windll.user32
user.FindWindowW.restype=win.c_void_p
def roundtrip(s,trained):
    s.call('陪我玩潮汐救援')
    s.wait('已载入训练策略' if trained else '基础策略')
    hwnd=win.c_void_p(user.FindWindowW('ServantTideRescue',None))
    pid=win.c_ulong()
    user.GetWindowThreadProcessId(hwnd,win.byref(pid))
    assert hwnd.value and pid.value
    parent=subprocess.check_output(['pwsh','-NoProfile','-Command',
        '(Get-CimInstance Win32_Process -Filter "ProcessId='+str(pid.value)+'").ParentProcessId'])
    if int(parent)!=s.child.pid:
        raise RuntimeError('Wrong driver window')
    for i,lane in enumerate([2,4,1,5,2,1,3,5,4,2,3,1]):
        current=win.c_ulong()
        user.GetWindowThreadProcessId(hwnd,win.byref(current))
        if current.value!=pid.value:
            raise RuntimeError('Game closed')
        if not user.PostMessageW(hwnd,0x100,48+lane,1):
            raise RuntimeError('Cannot dispatch move')
        time.sleep(.08)
        s.call('战场感知')
        s.wait('本回合' if i<11 else '再来一次')
    print('PASS 12 player moves and 12 bot responses')
def exercise(actor,train=False,baseline=False):
    session=Session(actor,exe)
    try:
        if train:
            msg=session.call('训练游戏 潮汐救援')['notice']
            print(msg)
            assert '已采用' in msg
            roundtrip(session,True)
        elif baseline:
            roundtrip(session,False)
        else:
            session.call('陪我玩潮汐救援')
            session.wait('基础策略')
    finally:
        session.close()
exercise('whale/fixture',baseline=True)
exercise('whale/fixture',True)
exercise('maple/fixture')
exercise('whale/other')
print('PASS independent actor and project policies')
manage('Uninstall','tide-rescue')
