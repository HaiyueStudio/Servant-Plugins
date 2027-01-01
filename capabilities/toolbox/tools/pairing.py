"""Isolated end-to-end tests for visual project permissions. No live account or personal profile."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from zipfile import ZipFile

base = Path(__file__).resolve().parents[1]
version = json.loads((base / "package.json").read_text("utf-8"))["version"]
scope = "whale/fixture"
peers = []


def control(op, deny=False, **kv):
    result = subprocess.run([broker, "--project-manage"], input=json.dumps(dict(op=op, **kv)).encode(),
                            stdout=subprocess.PIPE, check=True, timeout=10)
    reply = json.loads(result.stdout)
    assert reply["ok"] != deny, reply.get("message", "unexpected grant")
    return reply.get("data")


def probe(text, marker):
    result = subprocess.check_output([host, "--extension-test", "tools", text],encoding="utf-8",timeout=12)
    assert marker in result, "host response mismatch for " + text.split()[0]


class Rpc:
    def __init__(self, command, args, env=None):
        self.p = subprocess.Popen([command, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE,env=env)
        self.serial = 0
        peers.append(self)

    def rpc(self, method, deny=False, **params):
        self.serial += 1
        payload = dict(jsonrpc="2.0",id=str(self.serial),method=method,params=params)
        self.p.stdin.write(json.dumps(payload).encode()+b"\n")
        self.p.stdin.flush()
        response = json.loads(self.p.stdout.readline())
        assert response.get("id")==str(self.serial) and ("error" in response)==deny, "incorrect reply to "+method
        return response.get("result")

    def command(self, text="", actor=scope):
        return self.rpc("desktop.request",op="command" if text else "poll",text=text,scope=actor)

    def tool(self, name, deny=False, **arguments):
        result = self.rpc("tools/call",deny,name=name,arguments=arguments)
        return None if deny else json.loads(result["content"][0]["text"])

    def close(self):
        self.p.stdin.close()
        try:
            self.p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait()


def ui(action):
    picture = os.environ.get("SERVANT_QA_IMAGES")
    extra = [str(Path(picture)/"project-fixture.png")] if action=="approve" and picture else []
    subprocess.run([fixture, form, action, *extra], timeout=18, check=True)


def profile(grant):
    data = control("config",id=grant["id"])["config"]["mcpServers"]
    cfg, = data.values()
    assert Path(cfg["command"])==broker and cfg["args"][0]=="--project-profile"
    assert cfg["env"]=={"LOCALAPPDATA":str(work)} and "SERVANT_PROJECT_KEY" not in json.dumps(cfg)
    return cfg


def connect(cfg):
    peer = Rpc(cfg["command"],cfg["args"],{**os.environ,**cfg["env"]})
    peer.rpc("tools/list",True)
    peer.rpc("initialize",protocolVersion="2025-06-18")
    return peer


def connect_with_roots(cfg):
    peer=Rpc(cfg["command"],cfg["args"],{**os.environ,**cfg["env"]})
    peer.rpc("initialize",protocolVersion="2025-06-18",capabilities={"roots":{}})
    return peer


def roundtrip(cfg):
    probe("发送项目 studio | 来自本机测试宿主","等待对端读取")
    if "--sdk" in sys.argv:
        client = base / "target/mcp-qa/mcp-client.mjs"
        shutil.copyfile(base / "tools/mcp-client.mjs",client)
        subprocess.run(["node",client],input=json.dumps(cfg).encode(),check=True,timeout=20)
    else:
        peer=connect(cfg)
        msg=peer.tool("servant_next")["message"]
        assert msg["body"]=="来自本机测试宿主"
        peer.tool("servant_ack",id=msg["id"])
        peer.tool("servant_send",text="MCP synthetic reply")


def request(actor, name):
    notice=pet.command("配对项目 "+name,actor)["notice"]
    row,=control("list")["pending"]
    assert row["code"] in notice and row["scope"]==actor and row["name"]==name
    return {key:row[key] for key in ("code","scope","name")}


def approve(actor,name,direction):
    row=request(actor,name)
    result=control("approve",mode=direction,seconds=900,**row)
    control("approve",deny=True,mode=direction,seconds=900,**row)
    return next(g for g in control("list")["grants"] if g["id"]==result["id"])


def mail_ref(row):
    return {key:row[key] for key in ("id","scope","name")}


def verify_mail():
    grant=approve(scope,"mail-qa","both")
    allowed=mail_ref(grant)
    peer=connect(profile(grant))
    key="ac"*16
    def send():
        return peer.tool("servant_send",text="synthetic inbound",requestId=key)
    first=send()
    assert first["state"]=="waiting" and not first["replay"]
    repeated=send()
    assert repeated["queued"]==first["queued"] and repeated["replay"]
    peer.tool("servant_send",True,text="changed",requestId=key)
    peer.tool("servant_send",True,text="changed",requestId="bad")
    peer.tool("servant_send",True,text="changed",requestId=key,scope="other")
    detail=control("history",**allowed)
    assert len(detail["items"])==1 and "synthetic" not in json.dumps(detail)
    control("history",True,**{**allowed,"scope":"maple/fixture"})
    control("preview",True,message=first["queued"],inbound=False,**allowed)
    control("receive",True,message=first["queued"],**allowed)
    assert peer.tool("servant_status",id=first["queued"])["state"]=="waiting"
    mail=work/"mail-qa.exe"
    subprocess.run([compiler,"/nologo","/codepage:65001","/platform:x64","/r:System.Windows.Forms.dll,System.Drawing.dll",
                    "/out:"+str(mail),base/"tools/MailFixture.cs"],check=True,timeout=20)
    extras=[Path(os.environ["SERVANT_QA_IMAGES"])/"mail.png"] if os.environ.get("SERVANT_QA_IMAGES") else []
    subprocess.run([mail,form,str(grant["id"]),str(grant["expires"]),*extras],check=True,timeout=25)
    assert send()["state"]=="confirmed" and send()["replay"]
    assert peer.tool("servant_next")["message"] is None
    entries=control("history",**allowed)["items"]
    assert [x["state"] for x in entries]==["confirmed","withdrawn"]
    assert "已撤回" in pet.command("项目发件箱 mail-qa")["notice"]
    control("preview",True,message=first["queued"],inbound=True,**allowed)
    post=dict(text="local only",requestId="da"*16,**allowed)
    number=control("post",**post)["number"]
    assert control("post",**post)["replay"]
    peer.tool("servant_ack",True,id=number)
    assert "可撤回" in pet.command(f"发送状态 mail-qa | #{number}")["notice"]
    msg=peer.tool("servant_next")["message"]
    assert msg=={"id":number,"body":"local only"}
    assert "等待对端确认" in pet.command(f"发送状态 mail-qa | #{number}")["notice"]
    assert "无法撤回" in pet.command(f"撤回项目 mail-qa | #{number}")["notice"]
    control("withdraw",True,message=number,**allowed)
    assert peer.tool("servant_next")["message"]==msg
    peer.tool("servant_ack",id=number)
    peer.tool("servant_ack",id=number)
    assert control("post",**post)["state"]=="confirmed"
    queued=control("post",text="next",requestId="ff"*16,**allowed)
    probe(f"撤回项目 mail-qa | #{queued['number']}","已撤回")
    assert peer.tool("servant_next")["message"] is None
    assert control("post",text="next",requestId="ff"*16,**allowed)["state"]=="withdrawn"
    assert "已撤回" in pet.command(f"发送状态 mail-qa | {queued['number']}")["notice"]
    control("revoke",**allowed)
    peer.tool("servant_next",True)
    new=approve(scope,"mail-qa","both")
    control("post",True,**post)
    control("history",True,**allowed)
    assert not control("history",**mail_ref(new))["items"]
    control("revoke",**mail_ref(new))
    print("PASS idempotency, body-free history, stale identity, no blind ack, no recall after pull, host recall")


def verify_watches():
    a=approve(scope,"north","in")
    b=approve(scope,"south","both")
    x=connect(profile(a))
    y=connect(profile(b))
    first=x.tool("servant_send",text="north-only")
    second=y.tool("servant_send",text="south-only")
    assert "开始监听" in pet.command("监听项目\tnorth，south")["notice"]
    assert "未授权" in pet.command("监听项目 absent,south")["notice"]
    lock=sqlite3.connect(database)
    try:
        lock.execute("BEGIN IMMEDIATE")
        assert pet.command()=={}
    finally:
        lock.rollback()
        lock.close()
    # A locked mailbox cannot silently cancel subscriptions or starve a peer.
    time.sleep(0.4)
    assert "south-only" in pet.command()["notice"]
    assert "north-only" in pet.command()["notice"]
    assert pet.command()=={}
    assert x.tool("servant_status",id=first["queued"])["state"]=="taken"
    assert y.tool("servant_status",id=second["queued"])["state"]=="taken"
    assert "剩余 1" in pet.command("停止监听 north")["notice"]
    assert "已确认" in pet.command("确认项目 north | #"+str(first["queued"]))["notice"]
    assert "已确认" in pet.command("确认项目 south | #"+str(second["queued"]))["notice"]
    x.tool("servant_send",text="hidden")
    y.tool("servant_send",text="visible")
    time.sleep(2.05)
    assert "visible" in pet.command()["notice"]
    assert pet.command()=={}
    pet.command("帮助","maple/fixture")
    control("revoke",**mail_ref(b))
    control("revoke",**mail_ref(a))
    time.sleep(2.05)
    assert pet.command()=={}
    with sqlite3.connect(database) as db:
        for table in ["messages","mail_delivery","mail_keys","receipts","withdrawn"]:
            assert not db.execute("SELECT 1 FROM "+table).fetchone(),table
    db.close()
    print("PASS simultaneous scoped listeners, atomic replacement, individual stop and scope-change teardown")


def verify_diagnostic_disconnect():
    # A GUI process can outlive a calling shell that closed the redirected
    # stdout pipe. Exercise both a writable and a disconnected stderr pipe.
    for detached in (False, True):
        with subprocess.Popen([host,"--extension-test","tools","帮助"],
                              stdout=subprocess.PIPE,stderr=subprocess.PIPE) as proc:
            proc.stdout.close()
            if detached:
                proc.stderr.close()
            status=proc.wait(timeout=12)
            assert status==1, "diagnostic output disconnect failed"
            if not detached:
                assert b"panicked" not in proc.stderr.read()
    probe("帮助","读取摘要")
    print("PASS diagnostic pipe disconnect and subsequent host probe")


def verify_host_listener():
    grant=approve(scope,"live-fixture","in")
    peer=connect(profile(grant))
    body="/tools 文档 inert-fixture | 仅作为通知，不能执行"
    proc=subprocess.Popen([host,"--extension-test","tools","监听项目 live-fixture","--until-reaction","think"],
                          stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        assert proc.stdout.readline().strip()==b"READY tools", "listener did not start"
        event=peer.tool("servant_send",text=body)
        msg_id=event["queued"]
        out,err=proc.communicate(timeout=18)
        msg=f"项目 live-fixture #{msg_id}\n{body}".encode()
        expected=f"PASS tools reaction=think bytes={len(msg)} digest={hashlib.sha256(msg).hexdigest()} switched=true"
        assert proc.returncode==0 and out.strip()==expected.encode() and not err, "native notice mismatch"
        assert peer.tool("servant_status",id=msg_id)["state"]=="taken"
        probe(f"确认项目 live-fixture | #{msg_id}","已确认收件")
        assert peer.tool("servant_status",id=msg_id)["status"]=="confirmed"
        assert not list(work.rglob("*inert-fixture*"))
        print("PASS live native Hub poll, exact UTF-8 notice and reaction, scope switch and explicit ack")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        control("revoke",**mail_ref(grant))


def verify_v05():
    folder=work/"v05"
    with ZipFile(base.parents[1]/"dist/tools-0.5.0.zip") as old:
        old.extract("tools/dist/servant-tools.exe",folder)
    binary=folder/"tools/dist/servant-tools.exe"
    key=subprocess.check_output([binary,"--grant-project",scope,"v05","both"],encoding="ascii",timeout=5).strip()
    previous=Rpc(binary,["--stdio"])
    previous.rpc("initialize",protocol=1,instance="old",mode="live",
                 grants=["presentation.suggest","command.explicit","actor.scope"])
    assert "等待对端读取" in previous.command("发送项目 v05 | previous protected body")["notice"]
    old=Rpc(binary,["--project-mcp"],{**os.environ,"SERVANT_PROJECT_KEY":key})
    old.rpc("initialize",protocolVersion="2025-06-18")
    peer=Rpc(broker,["--project-mcp"],{**os.environ,"SERVANT_PROJECT_KEY":key})
    peer.rpc("initialize",protocolVersion="2025-06-18")
    with sqlite3.connect(database) as db:
        number,blob=db.execute("SELECT id,body FROM messages").fetchone()
        assert isinstance(blob,bytes)
    db.close()
    assert "旧版" in pet.command(f"发送状态 v05 | {number}")["notice"]
    assert "无法撤回" in pet.command(f"撤回项目 v05 | {number}")["notice"]
    assert peer.tool("servant_next")["message"]["body"]=="previous protected body"
    peer.tool("servant_ack",id=number)
    assert "等待对端读取" in pet.command("发送项目 v05 | new protected body")["notice"]
    old.tool("servant_next",True)
    msg=peer.tool("servant_next")["message"]
    assert msg["body"]=="new protected body"
    peer.tool("servant_ack",id=msg["id"])
    row,=control("list")["grants"]
    control("revoke",**mail_ref(row))
    print("PASS 0.5.0 encrypted queue migration and no silent fallback for new mail")


def verify_upgrade():
    # Optional local archive from the previous stage. No old user profile is opened.
    with ZipFile(base.parents[1]/"dist/tools-0.3.0.zip") as old:
        old.extract("tools/dist/servant-tools.exe",work/"previous")
    binary=work/"previous/tools/dist/servant-tools.exe"
    key=subprocess.check_output([binary,"--grant-project",scope,"legacy","both"],encoding="ascii",timeout=5).strip()
    old=Rpc(binary,["--project-mcp"],{**os.environ,"SERVANT_PROJECT_KEY":key})
    old.rpc("initialize",protocolVersion="2025-06-18")
    number=old.tool("servant_send",text="earlier synthetic event")["queued"]
    with sqlite3.connect(database) as db:
        assert db.execute("SELECT typeof(body) FROM messages").fetchone()==("text",)
    db.close()
    assert "earlier synthetic event" in pet.command("项目消息 legacy")["notice"]
    assert "已确认收件" in pet.command("确认项目 legacy | "+str(number))["notice"]
    updated=Rpc(broker,["--project-mcp"],{**os.environ,"SERVANT_PROJECT_KEY":key})
    updated.rpc("initialize",protocolVersion="2025-06-18")
    assert updated.tool("servant_status",id=number)["status"]=="confirmed"
    updated.tool("servant_send",text="upgraded synthetic event")
    with sqlite3.connect(database) as db:
        assert db.execute("SELECT typeof(body) FROM messages").fetchone()==("blob",)
    db.close()
    grant,=control("list")["grants"]
    assert not grant["paired"]
    control("revoke",id=grant["id"],scope=scope,name="legacy")
    updated.tool("servant_send",True,text="revoked")
    old.tool("servant_send",True,text="revoked")
    print(f"PASS actual 0.3.0 grant and queued plaintext consumed on {version}, new protected messages, revocation")


def verify():
    probe("配对项目 studio","待确认")
    row=request(scope,"studio")
    assert "未授权" in pet.command("监听项目 studio")["notice"]
    ui("cancel")
    control("approve",deny=True,seconds=900,mode="both",**{**row,"scope":"maple/fixture"})
    control("approve",deny=True,seconds=120000,mode="out",**row)
    assert not control("list")["grants"]
    ui("approve")
    grant,=control("list")["grants"]
    assert grant["mode"]=="both" and grant["scope"]==scope and 3500 < grant["expires"]-time.time() <= 3601
    cfg=profile(grant)
    assert "双向" in pet.command("项目授权")["notice"]
    assert "没有项目" in pet.command("项目授权","maple/fixture")["notice"]
    assert "开始监听" in pet.command("监听项目 studio")["notice"]
    roundtrip(cfg)
    peer=connect(cfg)
    peer.tool("servant_send",True,text="invalid",project="forged")
    peer.tool("servant_manage",True,op="list")
    peer.tool("servant_send",True,text="x"*4097)
    assert "MCP synthetic reply" in pet.command()["notice"]
    assert pet.command()=={}
    active=control("list")["grants"][0]
    assert active["inbox"]==1 and active["outbox"]==0 and active["contacted"]>0
    with sqlite3.connect(database) as db:
        digest, sealed=db.execute("select digest,sealed from grants join profiles on grants.id=owner").fetchone()
        assert isinstance(sealed,bytes) and digest not in json.dumps(cfg)
        blob=db.execute("select body from messages").fetchone()[0]
        assert isinstance(blob,bytes) and b"MCP synthetic reply" not in blob
    db.close()
    assert "synthetic" not in json.dumps(control("list"))
    ui("revoke")
    assert not control("list")["grants"]
    peer.tool("servant_next",True)
    retired=subprocess.run([broker,*cfg["args"]],input=b"",capture_output=True,timeout=8)
    assert retired.returncode!=0 and not retired.stdout
    print("PASS visual confirmation, direction, encrypted profile and messages, immediate revocation")
    request(scope,"studio")
    ui("rooted")
    guarded,=control("list")["grants"]
    assert guarded["bound"]
    if "--sdk" in sys.argv:
        subprocess.run(["node",base/"target/mcp-qa/mcp-client.mjs","--bound"],
                       input=json.dumps(profile(guarded)).encode(),check=True,timeout=20)
    ui("revoke")
    replacement=approve(scope,"studio","in")
    scoped=connect(profile(replacement))
    assert [t["name"] for t in scoped.rpc("tools/list")["tools"]]==["servant_send","servant_status"]
    scoped.tool("servant_next",True)
    scoped.tool("servant_send",text="different owner")
    assert "未授权此方向" in pet.command("发送项目 studio | denied")["notice"]
    time.sleep(2.1)
    assert "重新开启监听" in pet.command()["notice"]
    assert "开始监听" in pet.command("监听项目 studio")["notice"]
    assert pet.command(actor="maple/fixture")=={} and pet.command()=={}
    assert "different owner" in pet.command("项目消息 studio")["notice"]
    other=approve("maple/fixture","studio","out")
    out=connect(profile(other))
    assert {t["name"] for t in out.rpc("tools/list")["tools"]}=={"servant_next","servant_ack"}
    out.tool("servant_send",True,text="denied")
    assert "等待对端读取" in pet.command("发送项目 studio | maple-only","maple/fixture")["notice"]
    assert out.tool("servant_next")["message"]["body"]=="maple-only"
    control("revoke",deny=True,id=other["id"],name="studio",scope=scope)
    assert "未授权" in pet.command("项目消息 studio","whale/other")["notice"]
    bound=request("maple/fake","synthetic")
    control("approve",deny=True,mode="both",seconds=3600,root="file://host/other",**bound)
    item=control("approve",mode="both",seconds=3600,root="file:///d:/Fixtures/Synthetic%20Studio/",**bound)
    active=next(g for g in control("list")["grants"] if g["id"]==item["id"])
    assert active["bound"] and "Synthetic" not in json.dumps(active)
    pin=profile(active)
    blocked=Rpc(pin["command"],pin["args"])
    blocked.rpc("initialize",True,protocolVersion="2025-06-18")
    blocked.rpc("tools/call",True,name="servant_next",arguments={})
    if "--sdk" in sys.argv:
        subprocess.run(["node",base/"target/mcp-qa/mcp-client.mjs","--bound"],input=json.dumps(pin).encode(),check=True,timeout=20)
        assert "bound OK" in pet.command("项目消息 synthetic","maple/fake")["notice"]
        assert next(g for g in control("list")["grants"] if g["id"]==item["id"])["inbox"]==1
    if "--timeout" in sys.argv:
        slow=connect_with_roots(pin)
        slow.p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=8,method="tools/call",
            params=dict(name="servant_send",arguments=dict(text="silent-peer")))).encode()+b"\n")
        slow.p.stdin.flush()
        assert json.loads(slow.p.stdout.readline())["method"]=="roots/list"
        begin=time.monotonic()
        late=json.loads(slow.p.stdout.readline())
        assert late["id"]==8 and "超时" in late["error"]["message"] and time.monotonic()-begin>=9.5
        print("PASS unresponsive client timed out without sending")
    orphan=request(scope,"ignore")
    control("dismiss",code=orphan["code"])
    assert not control("list")["pending"]
    request(scope,"expire")
    with sqlite3.connect(database) as db:
        db.execute("update grants set expires=0")
        db.execute("update pairing set expires=0")
    db.close()
    out.tool("servant_next",True)
    assert control("list")=={"grants":[],"pending":[]}
    with sqlite3.connect(database) as db:
        for table in ["messages","profiles","grants","pairing","root_bindings","receipts"]:
            assert db.execute("SELECT count(*) FROM "+table).fetchone()[0]==0
    db.close()
    print("PASS same-name project isolation, no implicit resubscribe, expired grant and queue cleanup")


if __name__=="__main__":
    with tempfile.TemporaryDirectory(prefix="servant-project-pair-") as tmp:
        os.environ["LOCALAPPDATA"]=tmp
        work=Path(tmp)
        database=work/"HaiyuePet/tools/mailboxes.sqlite3"
        host=work/"HaiyuePet.exe"
        broker=work/"tools/dist/servant-tools.exe"
        form=work/"tools/dist/ServantProjects.exe"
        fixture=work/"manager-fixture.exe"
        shutil.copyfile(base.parents[2]/"Servant/target/release/haiyue-pet.exe",host)
        with ZipFile(base.parents[1]/"dist"/("tools-"+version+".zip")) as z:
            z.extractall(work)
        subprocess.run(["pwsh","-NoProfile","-File",work/"tools/tools/register.ps1","Install"],check=True)
        compiler=Path(os.environ["SystemRoot"])/"Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        subprocess.run([compiler,"/nologo","/codepage:65001","/platform:x64","/r:System.Windows.Forms.dll,System.Drawing.dll",
                        "/out:"+str(fixture),base/"tools/ProjectsFixture.cs"],check=True,timeout=20)
        try:
            pet=Rpc(broker,["--stdio"])
            pet.rpc("initialize",protocol=1,instance="qa",mode="live",
                    grants=["presentation.suggest","command.explicit","actor.scope"])
            if "--legacy" in sys.argv:
                verify_upgrade()
            if "--v05" in sys.argv:
                verify_v05()
            verify_mail()
            verify_watches()
            if "--native-listener" in sys.argv:
                verify_diagnostic_disconnect()
                verify_host_listener()
            verify()
            pet.rpc("shutdown")
        finally:
            for peer in peers:
                peer.close()
