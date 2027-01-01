"""Exercise the installed Tide Rescue driver with two isolated pilot styles."""
import ctypes as win
import hashlib
import json
import shutil
import sqlite3
import subprocess
import time
from contextlib import closing
from play_session import Session


def controls(session):
    ui = win.windll.user32
    ui.FindWindowW.restype = win.c_void_p
    hwnd = win.c_void_p(ui.FindWindowW('ServantTideRescue', None))
    pid = win.c_ulong()
    ui.GetWindowThreadProcessId(hwnd, win.byref(pid))
    assert hwnd.value and pid.value
    parent = subprocess.check_output(['pwsh', '-NoProfile', '-Command',
        f'(Get-CimInstance Win32_Process -Filter "ProcessId={pid.value}").ParentProcessId'], timeout=10)
    assert int(parent) == session.child.pid, 'Not our game'

    def send(key, click=False):
        current = win.c_ulong()
        ui.GetWindowThreadProcessId(hwnd, win.byref(current))
        assert current.value == pid.value and session.child.poll() is None
        if click:
            assert ui.PostMessageW(hwnd, 0x202, 0, (200 << 16) | (75 + (key - 49)*120))
        else:
            assert ui.PostMessageW(hwnd, 0x100, key, 1)
    return send


def lifecycle(ps, root, dist, broker, cmd):
    """Install a digest-pinned old driver, exercise its policy across a rollback."""
    current = dist/'catalog.json'
    catalog = json.loads(current.read_bytes())['plugins']
    desc, = [item for item in catalog if item['id'] == 'game.tide-rescue']

    def archived(version, pin):
        src = dist/f'game.tide-rescue-{version}.zip'
        assert hashlib.sha256(src.read_bytes()).hexdigest() == pin
        data = dict(desc, file=src.name, bytes=src.stat().st_size, version=version, sha256=pin)
        shutil.copyfile(src, root/src.name)
        old = root/f'legacy-{version}.json'
        old.write_text(json.dumps(dict(format=1, plugins=[data])), encoding='utf-8')
        return old

    old = archived('1.0.0', '33986bdc36f494ff90fb2416abbf0bde0dd280922f45b139d0cf1a98968d1ac7')
    previous = archived('1.1.0', 'db7d30cd45ff4220857b2538bae43dac3f66f2daf0a9cc415abb7c43738c609b')
    owner = 'whale/upgrade'
    def connect(catalog):
        ps('play', 'adapters', 'Connect', '-Catalog', catalog, '-Sha256', hashlib.sha256(catalog.read_bytes()).hexdigest())

    def launch(trained, legacy=False):
        s = Session(owner, broker)
        try:
            s.call('陪我玩潮汐救援')
            start = s.wait('已载入训练策略' if trained else '基础策略')
            assert ('默认配合' in start) != legacy
            send = controls(s)
            for lane in [1]*7 + [3]*5:
                send(48+lane)
                time.sleep(.025)
            if legacy:
                s.call('战场感知')
            result = s.wait('再来一次')
            assert ('共 96 分' if trained else '共 72 分') in result, result
        finally:
            s.close()

    connect(old)
    ps('play','adapters','Install','tide-rescue')
    assert '开启' in cmd(owner, '开启陪玩学习')
    assert '已采用' in cmd(owner, '自迭代游戏 潮汐救援')
    launch(True, legacy=True)
    initial = cmd(owner, '学习报告 潮汐救援')
    assert '尚无有效对局' in initial
    connect(current)
    ps('play','adapters','Upgrade','tide-rescue')
    assert '暂无训练记录' in cmd(owner, '学习报告 潮汐救援')
    launch(False)
    assert '已采用' in cmd(owner, '自迭代游戏 潮汐救援')
    launch(True)
    updated = cmd(owner, '学习报告 潮汐救援')
    assert '尚无有效对局' not in updated
    ps('play','adapters','Rollback','tide-rescue')
    launch(True, legacy=True)
    assert cmd(owner, '学习报告 潮汐救援') == initial
    ps('play','adapters','Upgrade','tide-rescue')
    assert cmd(owner, '学习报告 潮汐救援') == updated
    print('PASS Tide Rescue 1.0.0 round trip with', desc['version'], 'restored both policies and reports', flush=True)
    ps('play','adapters','Uninstall','tide-rescue')

    # Exercise a gain AND a loss on the same public sea as tests/forecast.rs.
    # These were selected to exercise branches, not to measure effectiveness.
    routes = [
        ('whale/forecast', [5,1,3,4,2,3,1,1,5,4,2,5], (86,87)),
        ('maple/forecast', [2,4,1,3,1,1,5,5,3,3,3,2], (90,89)),
    ]
    fast = [1,4,5,3,2,1,5,3,1,5,4,3]

    def compare(arm):
        reports=[]
        for scope,route,scores in routes:
            assert '暂无训练记录' in cmd(scope, '学习报告 潮汐救援')
            assert '开启' in cmd(scope, '开启陪玩学习')
            assert '已采用' in cmd(scope, '自迭代游戏 潮汐救援')
            assert '尚无有效对局' in cmd(scope, '学习报告 潮汐救援')
            for _ in range(2):
                pilot(scope,broker,cmd,fast,expected=106)
            if arm:
                # Ensure report contents differ beyond the version heading.
                pilot(scope,broker,cmd,fast,expected=107,prior=100)
            pilot(scope,broker,cmd,route,expected=scores[arm],prior=100)
            reports.append(cmd(scope,'学习报告 潮汐救援'))
        return reports

    def verify(reports):
        for (scope,_,_),report in zip(routes,reports,strict=True):
            assert cmd(scope,'学习报告 潮汐救援')==report

    connect(previous)
    ps('play','adapters','Install','tide-rescue')
    initial=compare(0)
    connect(current)
    ps('play','adapters','Upgrade','tide-rescue')
    updated=compare(1)
    for a,b in zip(initial,updated,strict=True):
        assert a.splitlines()[1:]!=b.splitlines()[1:]
    ps('play','adapters','Rollback','tide-rescue')
    verify(initial)
    ps('play','adapters','Upgrade','tide-rescue')
    verify(updated)
    print('PASS Tide Rescue 1.1.0 round trip with',desc['version'],'paired native gains and losses, scoped report recovery',flush=True)


def pilot(scope, broker, cmd, lanes, expected=None, prior=None, takeover=False, revoke=False, trained=False):
    session = Session(scope, broker)
    def scene(word):
        time.sleep(.08)
        session.call('战场感知')
        return session.wait(word)
    try:
        session.call('陪我玩潮汐救援')
        start = session.wait('基础策略' if expected is None and not trained else '已载入训练策略')
        assert ('默认配合' if prior is None else f'换道节奏 {prior}%') in start, start
        send = controls(session)
        if takeover:
            send(72)
            assert '仍由你决定' in scene('建议直升机')
            send(113)
            scene('手动接管')
            send(113)
            scene('搭档已接手')
        for i, lane in enumerate(lanes):
            send(48+lane, click=i % 2 == 0)
            if i == 5 and revoke:
                scene('本回合')
                cmd(scope, '关闭陪玩学习')
                cmd(scope, '开启陪玩学习')
            time.sleep(.025)
        result = session.wait('再来一次')
        print(scope, start, result, flush=True)
        if expected is not None:
            assert f'共 {expected} 分' in result, result
        if takeover:
            assert '含接管，不采样' in result
        scene('再来一次')  # querying a finished game must never double count
        return result
    finally:
        session.close()

def exercise(broker, profile, cmd, chart):
    def rows(owner):
        with closing(sqlite3.connect(profile/'play/profiles.sqlite3')) as db:
            return db.execute("""SELECT won,samples,measured,applied FROM pace_recent
                WHERE scope=? AND driver='tide-rescue' ORDER BY round_no""", (owner,)).fetchall()

    def play(lanes, expected=None, prior=None, takeover=False, revoke=False):
        return pilot(scope,broker,cmd,lanes,expected,prior,takeover,revoke)

    for scope, lanes, rate, base, adjusted in [
        ('whale/fixture', [1]*7+[3]*5, 9, 96, 98),
        ('maple/fixture', [1,4,5,3,2,1,5,3,1,5,4,3], 100, 106, 107)]:
        play(lanes)
        assert not rows(scope)
        for action, word in [('训练游戏','已采用'), ('回退训练','已回退'),
                             ('自迭代游戏','已采用'), ('自迭代游戏','保留原策略')]:
            result = cmd(scope, action+' 潮汐救援')
            assert word in result, result
        assert '开启' in cmd(scope, '开启陪玩学习')
        play(lanes, base, takeover=True)
        play(lanes, base, revoke=True)
        assert not rows(scope), rows(scope)
        play(lanes, base)
        play(lanes, base)
        play(lanes, adjusted, prior=rate)
        assert rows(scope) == [(1,11,rate,None)]*2 + [(1,11,rate,rate)], rows(scope)
        assert not rows(scope.split('/')[0]+'/different')
        # Deliberately hit every reef twice. A poor streak suspends adaptation
        # without teaching the pilot's mistakes. One successful run recovers it.
        for _ in range(2):
            play([3,3,2,2,5,5,4,4,2,2,1,1], 11, prior=rate)
        play(lanes, base)
        shared = [4,4,5,3,2,1,5,5,5,4,2,2]
        play(shared, 97 if rate == 9 else 98, prior=rate)
        assert rows(scope)[3:] == [(0,11,45,rate)]*2 + [(1,11,rate,None), (1,11,64,rate)], rows(scope)
        if scope == 'whale/fixture':
            chart(scope, '潮汐救援', 'tide-rescue', 7, (24,24))
        else:
            cmd(scope, '忘记陪玩习惯')
        assert not rows(scope)
        play(lanes, base)  # forgetting pace leaves the independently trained policy
        print('PASS', scope, 'hint, takeover, re-grant, paired scores, scope and erasure', flush=True)
