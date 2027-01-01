"""Drive the gallery's actual --appearance transactions while the native test process renders."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import time
from zipfile import ZipFile


def load(path):
    return json.loads(path.read_text("utf-8-sig"))


class Live:
    def __init__(self, host, index):
        self.host = host
        self.root = root = host.parent
        assert root == Path(os.environ["LOCALAPPDATA"])
        assert root.name.startswith("servant-results-") and (root / "fixture-only").is_file()
        self.db = root / "HaiyuePet/avatars.sqlite3"
        assert not self.db.exists()
        (root / "with-gallery").touch()
        self.source = root / "repository"
        shutil.copytree(index, self.source)
        subprocess.run([sys.executable, Path(__file__).resolve().parents[3] /
                        "packages/appearance-hya/fixtures.py", self.source], check=True, timeout=35)
        manifest = load(self.source / "index.json")
        self.parent = manifest["provider"]
        self.assets = {item["id"]: item for item in manifest["assets"]}
        self.upgrade = load(self.source / "parent.json")["provider"]
        self.child = self.candidate("child")
        self.bad = self.candidate("corrupt")
        self.calls = {"base": self.provider(self.parent), "updated": self.provider(self.upgrade)}
        self.calls.update({key: self.asset(key, item, root / "avatars") for key, item in self.assets.items()})
        self.apply(*self.calls["base"])
        for key in self.assets:
            self.apply(*self.calls[key])
        self.base = {}
        self.pages = {}
        self.reserve = None

    def verify(self, row):
        path = self.source / row["file"]
        assert hashlib.sha256(path.read_bytes()).hexdigest() == row["sha256"].lower()
        return path

    def provider(self, row):
        return ("install-provider", self.verify(row))

    def candidate(self, label):
        row = next(a for a in load(self.source / (label+".json"))["assets"] if a["id"]=="haiyue.whale")
        folder = self.root / label
        with ZipFile(self.verify(row)) as archive:
            archive.extractall(folder)
        return self.asset(label, row, folder)

    def asset(self, label, row, folder):
        link = self.root / (label+".binding")
        link.write_text(json.dumps(row["binding"]), encoding="utf-8")
        return ("install-asset", folder / row["id"], link)

    def command(self, *args, reject=False):
        process = subprocess.run([self.host, "--appearance", *args], capture_output=True, timeout=15)
        if reject:
            assert process.returncode != 0, args[0]
            return
        assert process.returncode == 0, (args[0], process.stderr.decode("utf-8","replace")[-600:])
        return json.loads(process.stdout)

    def apply(self, *args):
        state = self.command("status")
        return self.command("if-match", state["revision"], *args)

    def prepare(self, role):
        # Simulate the second profile already having been selected, between launches only.
        if role == "maple":
            with closing(sqlite3.connect(self.db)) as db, db:
                assert db.execute("UPDATE active SET profile='maple' WHERE profile='whale'").rowcount==1
        self.role = role
        self.own = "haiyue."+role
        self.other = "haiyue."+("maple" if role=="whale" else "whale")
        self.frame = None
        self.actions = None
        self.count = 0
        self.completed = []
        self.progress = "boot"

    def start(self, role, phase):
        assert self.frame and self.actions is None and self.role==role
        self.phase = phase
        self.actions = self.steps(phase)
        self.advance()

    def advance(self):
        try:
            self.progress, self.expected = next(self.actions)
            print("gallery",self.role,self.phase,self.progress,flush=True)
        except StopIteration:
            self.actions = None
            self.completed.append(self.phase)
            (self.root / ("resume-"+self.phase+"-"+self.role)).touch()

    def presented(self, role, frame):
        assert frame["actor"]==self.role==role
        if self.frame is None:
            assert frame["skin"]==self.own and frame["sheets"]>0
            self.frame=frame
            self.remember(frame)
            return
        assert self.actions and frame["revision"]!=self.frame["revision"], ("unexpected refresh", self.progress, frame)
        assert frame["skin"]==self.expected, (self.progress, frame)
        if self.phase=="game":
            assert frame["controller"]>self.frame["controller"] and frame["controller"]>=4
        if not frame["skin"]:
            assert frame["sheets"]==0 and not frame["appearance"] and frame["visible"]==frame["atlas"]
            if self.reserve is None:
                self.reserve=frame["atlas"]
            assert self.reserve==frame["atlas"] and self.reserve not in {x["atlas"] for x in self.base.values()}
        else:
            assert frame["sheets"]>0
            assert frame["visible"]!=frame["atlas"], ("expected actual HYA action page",frame)
            page=self.pages.setdefault((self.expected,self.phase),frame["visible"])
            assert page==frame["visible"]
            if (self.other,self.phase) in self.pages and self.expected!=self.other:
                assert page!=self.pages[self.other,self.phase]
            self.remember(frame)
            assert frame["atlas"]==self.base[self.expected]["atlas"]
            old=self.base[self.expected]
            if self.progress=="parent-upgrade":
                assert frame["appearance"]=="servant.hya 1.1.1"
                assert math.isclose(frame["run"], old["run"]*.88/.81, rel_tol=1e-5)
            else:
                assert frame["run"]==old["run"] and frame["appearance"]=="servant.hya 1.1.0"
            if self.progress=="child-upgrade":
                assert math.isclose(frame["think"],old["think"]*.86/.90,rel_tol=1e-5)
            else:
                assert frame["think"]==old["think"]
        self.count+=1
        self.frame=frame
        self.advance()

    def remember(self,frame):
        if frame["skin"] not in self.base:
            assert frame["atlas"] not in {v["atlas"] for v in self.base.values()}
            self.base[frame["skin"]]=frame

    def wear(self, key):
        return ("wear-asset",key,self.role,self.frame["skin"])

    def steps(self, phase):
        own,other=self.own,self.other
        parent=self.parent["id"]
        if phase=="game":
            self.apply(*self.wear(other))
            yield "playing-away",other
            self.apply(*self.wear(own))
            yield "playing-home",own
        elif phase=="review":
            old=self.command("status")["revision"]
            # Race two identical confirmations. Only the first one may commit.
            def wear_once(_):
                return subprocess.run([self.host,"--appearance","if-match",old,*self.wear(other)],
                                      capture_output=True,timeout=15)
            with ThreadPoolExecutor(max_workers=2) as pool:
                outcomes=list(pool.map(wear_once,range(2)))
            assert sum(p.returncode==0 for p in outcomes)==1
            assert self.command("status")["current"]["skin"]==other
            yield "outfit",other
            self.command("if-match",old,"disable-asset",other,reject=True)
            self.command("wear-asset",own,"wrong",other,reject=True)
            self.command(*self.bad,reject=True)
            self.apply("disable-provider",parent)
            yield "parent-off",""
            self.apply("enable-provider",parent)
            yield "parent-on",other
            self.apply("disable-asset",other)
            yield "child-off",""
            self.apply("enable-asset",other)
            yield "child-on",other
            self.apply(*self.wear(own))
            yield "home",own
        else:
            # Hold an unrelated transaction for longer than an observation interval.
            # Neither a transient value nor its rollback may reach the renderer.
            with closing(sqlite3.connect(self.db)) as db:
                db.execute("BEGIN EXCLUSIVE")
                db.execute("UPDATE actor SET skin=? WHERE id=?",(other,self.role))
                time.sleep(1.05)
                db.rollback()
            self.apply(*self.calls["updated"])
            yield "parent-upgrade",own
            self.apply("rollback-provider",parent)
            yield "parent-rollback",own
            target="haiyue.whale"
            if target!=own:
                self.apply(*self.wear(target))
                yield "before-upgrade",target
            self.apply(*self.child)
            yield "child-upgrade",target
            with closing(sqlite3.connect(self.db)) as db,db:
                assert db.execute("UPDATE skin SET data=x'00' WHERE id=? AND slot=0",(target,)).rowcount==1
            yield "verified-backup",target
            self.apply("rollback-asset",target)
            yield "child-rollback",target
            self.apply("remove-provider",parent)
            yield "waiting-for-parent",""
            self.apply(*self.calls["base"])
            yield "dependency-restored",target
            self.apply("remove-asset",target)
            yield "uninstalled",""
            self.apply(*self.calls[target])
            yield "restored",target
            if target!=own:
                self.apply(*self.wear(own))
                yield "home",own

    def finish(self,role):
        assert self.completed==["review","report","game"] and self.frame["skin"]==self.own
        assert self.command("status")["current"]["actor"]==role
        assert self.count==(17 if role=="whale" else 19)
        print("PASS live gallery",role,self.count,"GPU updates, reviewed draft, scoped play, listener and rollback",flush=True)
