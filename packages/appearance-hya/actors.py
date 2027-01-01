"""Prepare two known actors in the isolated offline gallery fixture."""
from pathlib import Path
import sqlite3
import sys

path=Path(sys.argv[1]).resolve(strict=True)
if not path.parents[2].name.startswith("servant-appearance-qa-") or path.parents[1].name!="gallery-profile":
    raise ValueError("Not an isolated gallery test database")
actors=[("maple","小枫","haiyue.maple"),("whale","小鲸","haiyue.whale")]
with sqlite3.connect(path) as db:
    if sys.argv[2]=="seed":
        db.executemany("INSERT INTO actor VALUES(?,?,?)",actors)
        db.execute("INSERT INTO active VALUES(1,'whale')")
    assert db.execute("SELECT * FROM actor ORDER BY id").fetchall()==actors
    assert db.execute("SELECT profile FROM active").fetchall()==[("whale",)]
