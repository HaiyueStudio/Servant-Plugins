"""Packaged local MCP diagnostic checks. Uses disposable profiles and synthetic messages only."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import time
from threading import Barrier
from zipfile import ZipFile

import pairing as p

DIST = p.base.parents[1] / "dist"
OLD = "0981cbac083c1b1d13098624009b1e8c765720f8753c9b63fa2fc7f8eb24ab46"


def unpack(archive, digest, folder):
    assert hashlib.sha256(archive.read_bytes()).hexdigest() == digest.lower()
    with ZipFile(archive) as z:
        z.extractall(folder)
    return folder / "tools/dist/servant-tools.exe"


def start(exe):
    p.broker = exe
    p.pet = p.Rpc(exe, ["--stdio"])
    p.pet.rpc("initialize", protocol=1, instance="isolated", mode="live",
              grants=["presentation.suggest", "command.explicit", "actor.scope"])


def report(row):
    return p.control("diagnostics", **p.mail_ref(row))


def totals(row):
    return {e["code"]: e["total"] for e in report(row)["events"]}


def mutate(query, args):
    db = sqlite3.connect(p.database)
    try:
        with db:
            assert db.execute(query, args).rowcount == 1
    finally:
        db.close()


def run(upgrade):
    catalog = json.loads((DIST / "catalog.json").read_text("utf-8"))
    pkg, = [item for item in catalog["plugins"] if item["id"] == "tools"]
    current = unpack(DIST / pkg["file"], pkg["sha256"], p.work)
    if upgrade:
        old = unpack(DIST / "tools-0.15.0.zip", OLD, p.work / "legacy")
        start(old)
    else:
        start(current)

    a = p.approve("whale/fixture", "studio", "both")
    b = p.approve("maple/fixture", "studio", "in")
    seed = p.connect(p.profile(a))
    assert "等待对端读取" in p.pet.command("发送项目 studio | PRIVATE_LOCAL")["notice"]
    number = seed.tool("servant_send", text="PRIVATE_REMOTE", requestId="a"*32)["queued"]
    seed.close()
    if upgrade:
        p.pet.close()
        start(current)
        assert not report(a)["events"] and report(a)["contacted"] > 0

    cfg = p.profile(a)
    one = p.connect(cfg)
    two = p.connect(p.profile(b))
    tag = p.diagnostic(one, True, True)
    other = p.diagnostic(two, True, False)
    assert tag != other
    assert tag in p.pet.command("项目诊断 studio")["notice"]
    assert other in p.pet.command("项目诊断 studio", "maple/fixture")["notice"]
    assert "未授权" in p.pet.command("项目诊断 studio", "whale/other")["notice"]
    assert other not in json.dumps(report(a)) and tag not in json.dumps(report(b))
    for op in ("clearActivity", "diagnostics"):
        p.control(op, deny=True, **(p.mail_ref(b) | {"id": a["id"]}))
        one.tool("servant_manage", True, op=op)
        one.tool("servant_probe", True, op=op)
    one.tool("servant_probe", True, text="DO_NOT_ARCHIVE")
    assert report(a)["check"] == tag
    assert one.tool("servant_status", id=number)["state"] == "waiting"
    sent = one.tool("servant_send", text="PRIVATE_REMOTE", requestId="a"*32)
    assert sent["queued"] == number and sent["replay"]
    assert totals(a)["Retry"] == 1
    assert all(w not in json.dumps(report(a)) for w in ["PRIVATE_", "DO_NOT_ARCHIVE", "studio", cfg["args"][1]])
    assert totals(b) == {"Connected": 1, "Probe": 1}
    print("PASS matching probe receipts, isolated diagnostics, no message access, rejected admin and side effects", flush=True)

    workers, samples = 8, 64
    clients = [p.connect(cfg) for _ in range(workers)]
    gate = Barrier(workers, timeout=8)

    def probe_series(client):
        gate.wait()
        return [p.diagnostic(client, True, True) for _ in range(samples)]

    before = totals(a)["Probe"]
    with ThreadPoolExecutor(max_workers=workers) as pool:
        all_codes = {x for series in pool.map(probe_series, clients) for x in series}
    assert len(all_codes) == samples * workers
    assert totals(a)["Probe"] == before + samples * workers
    assert report(a)["check"] in all_codes
    assert tag not in json.dumps(report(a)) and report(b)["check"] == other
    with sqlite3.connect(p.database) as db:
        assert db.execute("select count(*) from project_probes").fetchone()[0] == 2
        assert db.execute("select count(*) from project_activity").fetchone()[0] <= 2*17
        assert db.execute("select count(*) from mail_delivery where taken is not null").fetchone()[0] == 0
    db.close()
    mutate("update project_probes set expires=unixepoch()-1 where owner=?", (a["id"],))
    assert not report(a)["check"] and report(b)["check"] == other
    print("PASS 8 concurrent peers, 512 checks, bounded counters, last-check replacement, expiry, untouched delivery flags", flush=True)

    if upgrade:
        snapshot = totals(a)
        fallback = p.Rpc(old, cfg["args"])
        fallback.rpc("initialize", protocolVersion="2025-06-18")
        fallback.tool("servant_probe", True)
        original = fallback.tool("servant_next")["message"]
        assert original["body"] == "PRIVATE_LOCAL"
        fallback.tool("servant_ack", id=original["id"])
        fallback.close()
        assert totals(a) == snapshot
        resumed = p.connect(p.profile(a))
        assert resumed.tool("servant_next")["message"] is None
        assert resumed.tool("servant_status", id=number)["state"] == "waiting"
        assert totals(a)["Empty"] == 1
        print("PASS 0.15.0 upgrade, legacy read and ack after rollback, no invented activity, re-upgrade", flush=True)

    if "--deadline" in sys.argv:
        started = time.monotonic()
        fresh = p.diagnostic(one, True, True)
        assert fresh in p.pet.command("项目诊断 studio")["notice"]
        print("BEGIN two-minute expiry on live stdio sessions", flush=True)
        time.sleep(121)
        assert fresh not in p.pet.command("项目诊断 studio")["notice"]
        assert not report(a)["check"] and totals(a)["Probe"] == before + samples * workers + 1
        assert one.tool("servant_status", id=number)["state"] == "waiting"
        assert p.diagnostic(one, True, True) != fresh
        print(f"PASS live self-check expired after {time.monotonic()-started:.1f}s observation, mailbox untouched", flush=True)

    saved = p.profile(b)
    mutate("update profiles set sealed=x'' where owner=?", (b["id"],))
    assert "失效" in report(b)["configState"]
    p.control("config", deny=True, id=b["id"])
    assert "失效" in p.pet.command("项目诊断 studio", "maple/fixture")["notice"]
    p.control("revoke", **p.mail_ref(b))
    two.tool("servant_probe", True)
    replacement = p.approve("maple/fixture", "studio", "both")
    assert replacement["id"] != b["id"] and p.profile(replacement)["args"] != saved["args"]
    p.control("clearActivity", deny=True, **p.mail_ref(b))
    assert not report(replacement)["events"] and not report(replacement)["check"]
    for row in [a, replacement]:
        p.control("revoke", **p.mail_ref(row))
    for client in clients:
        client.tool("servant_probe", True)
    with sqlite3.connect(p.database) as db:
        assert not db.execute("select * from project_activity").fetchall()
        assert not db.execute("select * from project_probes").fetchall()
    db.close()
    print("PASS damaged profile, blocked config, revocation during live sessions, re-pairing, cascade cleanup", flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="servant-diagnostics-") as tmp:
        os.environ["LOCALAPPDATA"] = tmp
        p.work = Path(tmp)
        p.database = p.work / "HaiyuePet/tools/mailboxes.sqlite3"
        try:
            run("--upgrade" in sys.argv)
        finally:
            for peer in p.peers:
                peer.close()
