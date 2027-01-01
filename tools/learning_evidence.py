"""Inspect only paired synthetic trials from an isolated extension test."""
import os
import sqlite3
from contextlib import closing
from pathlib import Path


def check(actor, game, fit, held):
    path = Path(os.environ['LOCALAPPDATA']) / 'HaiyuePet/adapters/skills.sqlite3'
    with closing(sqlite3.connect(path.as_uri() + '?mode=ro', uri=True)) as db:
        rows = db.execute("""
            SELECT t.status, e.exhaustive, e.fit_n, e.held_n, e.fit_wins, e.fit_losses,
                   e.held_wins, e.held_losses, t.before, t.after, t.control, t.held
            FROM driver_trials t LEFT JOIN driver_evidence e ON e.trial=t.id
            WHERE t.actor=? AND t.driver=? ORDER BY t.id
            """, (actor, 'adapter.' + game)).fetchall()
    assert [r[0] for r in rows[:2]] == ['reverted', 'rollback'], rows
    assert any(r[0] == 'accepted' for r in rows) and rows[-1][0] == 'rejected'
    for status, full, n, m, a, b, c, d, before, after, base, result in rows:
        assert (full, n, m) == (1, fit, held), rows
        if status in ('accepted', 'reverted'):
            assert a and c and not (b or d) and before < after and base < result, rows
        if status == 'rollback':
            assert b and d and before > after and base > result, rows
    print('PASS paired evaluation', game, rows, flush=True)
