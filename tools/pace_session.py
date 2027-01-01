"""Real two-way behavior changes. Script input only to the verified child game."""
from contextlib import closing
import hashlib
import json
import re
import sqlite3
import subprocess
from zipfile import ZipFile

from tide_session import pilot
from play_session import Session

OLD_HASH = '377dd18e7016c4830e395ba41964149f1b0267f95a908ccf55a2f15b6087881a'
ROUTES = {9: [1]*7+[3]*5, 100: [1,4,5,3,2,1,5,3,1,5,4,3]}
TITLE = '学习报告 潮汐救援'


def exercise(root, profile, dist, current, native, upgrade):
    broker = current
    games = json.loads((dist/'catalog.json').read_bytes())['plugins']
    version, = [g['version'] for g in games if g['id']=='game.tide-rescue']
    if upgrade:
        original=dist/'play-0.49.0.zip'
        assert hashlib.sha256(original.read_bytes()).hexdigest()==OLD_HASH
        with ZipFile(original) as z:
            z.extractall(root/'previous')
        old=root/'previous/play/dist/servant-play.exe'

    def activate(exe):
        nonlocal broker
        broker=exe
        subprocess.run(['pwsh','-NoProfile','-File',exe.parent.parent/'tools/register.ps1','Install'],
                       check=True,timeout=20)
        record=json.loads((profile/'extensions/play.json').read_text('utf-8-sig'))
        assert record['sha256']==hashlib.sha256(exe.read_bytes()).hexdigest()
        print('Registered',record['version'],flush=True)

    def command(scope,text):
        s=Session(scope,broker)
        try:
            return s.call(text)['notice']
        finally:
            s.close()

    def observations(scope):
        with closing(sqlite3.connect((profile/'play/profiles.sqlite3').as_uri()+'?mode=ro',uri=True)) as db:
            return db.execute("""SELECT round_no, won, samples, measured, applied FROM pace_recent
                WHERE scope=? AND driver='tide-rescue' AND version=? ORDER BY round_no""",(scope,version)).fetchall()

    def play(rate, expected, revoke=False):
        before=observations(scope)
        response=pilot(scope,broker,command,ROUTES[rate],prior=expected,revoke=revoke,trained=True)
        assert '救援成功' in response and f'换道 {rate}%' in response,response
        round_no=before[-1][0]+1 if before else 1
        after=observations(scope)
        assert after==(before if revoke else (before+[(round_no,1,11,rate,expected)])[-12:]),after
        return int(re.search(r'共 (\d+) 分', response)[1])

    actors=['whale/fixture','maple/fixture']
    for scope,initial,changed,first,second,normal,adapted,returning in [
            (actors[0],9,100,32,49,62,82,[91,56,44,35,29,14]),
            (actors[1],100,9,77,60,47,27,[19,54,66,75,81,95])]:
        if upgrade:
            activate(old)
        assert '尚无有效对局' in command(scope,TITLE)
        assert '已采用' in command(scope,'自迭代游戏 潮汐救援')
        assert '已开启' in command(scope,'开启陪玩学习')
        for i in range(5):
            play(initial,None if i<2 else initial)
        play(changed,initial)
        saved=observations(scope)
        if upgrade:
            activate(current)
            assert observations(scope)==saved
        assert '连续 1/3 局' in command(scope,TITLE)
        play(changed,first)
        assert '连续 2/3 局' in command(scope,TITLE)
        play(changed,second)
        stable=command(scope,TITLE)
        assert '快速跟随已关闭' in stable and f'建议节奏 {normal}' in stable,stable
        assert '快速跟随已开启' in command(scope,'开启快速跟随')
        report=command(scope,TITLE)
        for text in [f'建议节奏 {adapted}',f'长期节奏 {normal}','平均相差','连续 3 局节奏变化']:
            assert text in report,report
        assert f'近期调整至 {adapted}' in command(scope,'陪玩习惯')
        assert '尚无有效对局' in command(scope.split('/')[0]+'/other',TITLE)
        assert '快速跟随已关闭' in command(scope,'关闭快速跟随')
        assert command(scope,TITLE)==stable
        assert '快速跟随已开启' in command(scope,'开启快速跟随')
        if scope==actors[0]:
            assert '尚无有效对局' in command(actors[1],TITLE)
            assert f'建议节奏 {adapted}' in native('play',TITLE)
        if upgrade:
            activate(old)
            previous=command(scope,TITLE)
            assert f'建议节奏 {normal}' in previous and '修正' not in previous
            # Revoke the old round before settlement so it cannot change the
            # evidence used for the immediately following paired comparison.
            before_score=play(changed,normal,revoke=True)
            activate(current)
            assert command(scope,TITLE)==stable
            assert '快速跟随已开启' in command(scope,'开启快速跟随')
            assert command(scope,TITLE)==report
        score=play(changed,adapted)
        if upgrade:
            print(f'PAIRED {scope} baseline={normal} adjusted={adapted} observed={changed} old_score={before_score} score={score}',flush=True)
        # After only four rounds of the second style, returning quickly to
        # the first style should trigger the longer confirmation period.
        for n,prior in enumerate(returning,1):
            play(initial,prior)
            current_report=command(scope,TITLE)
            if n<=4:
                assert f'连续 {n}/5 局' in current_report,current_report
            elif n==5:
                assert f'建议节奏 {returning[-1]}' in current_report,current_report
        assert len(observations(scope))==12
        previous=observations(scope)
        assert '已关闭' in command(scope,'关闭陪玩学习')
        assert '请先开启陪玩学习' in command(scope,'开启快速跟随')
        disabled=command(scope,TITLE)
        assert '已停用' in disabled and '建议节奏' not in disabled and '建议修正' not in disabled
        pilot(scope,broker,command,ROUTES[changed],trained=True)
        assert observations(scope)==previous
        print('PASS',scope,'two changes, cautious return, bounded evidence, disabled reads and writes',flush=True)
    untouched=observations(actors[1])
    assert '已删除' in command(actors[0],'忘记陪玩习惯')
    assert not observations(actors[0]) and observations(actors[1])==untouched
    assert '已删除' in command(actors[1],'忘记陪玩习惯') and not observations(actors[1])
    print('PASS independent erasure and same project isolation',flush=True)
