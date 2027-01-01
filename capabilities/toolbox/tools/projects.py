"""Exercise MCP in two directions against the real host. Only ephemeral synthetic mailboxes."""
from pathlib import Path
import os,subprocess,tempfile,json,shutil,sys,time

base=Path(__file__).resolve().parents[1]
exe=base/"dist/servant-tools.exe"
scope="whale/fixture"
with tempfile.TemporaryDirectory(prefix="servant-mcp-") as tmp:
    os.environ["LOCALAPPDATA"]=tmp
    host=Path(tmp)/"HaiyuePet.exe"
    shutil.copyfile(base.parents[2]/"Servant/target/release/haiyue-pet.exe",host)
    subprocess.run(["pwsh","-NoProfile","-File",base/"tools/register.ps1","Install"],check=True)
    def probe(cmd,expect):
        result=subprocess.check_output([host,"--extension-test","tools",cmd],encoding="utf8")
        assert expect in result,result
    key=subprocess.check_output([exe,"--grant-project",scope,"testing","both"],encoding="ascii").strip()
    peer=subprocess.Popen([exe,"--project-mcp"],env={**os.environ,"SERVANT_PROJECT_KEY":key},stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    serial=0
    def call(method,p,denied=False):
        global serial
        serial+=1
        peer.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=p)).encode()+b"\n")
        peer.stdin.flush()
        result=json.loads(peer.stdout.readline())
        assert result["id"]==serial and ("error" in result)==denied,result
        return result.get("result")
    def tool(name,args,deny=False):
        v=call("tools/call",dict(name=name,arguments=args),deny)
        if not deny:return json.loads(v["content"][0]["text"])
    pet=subprocess.Popen([exe,"--stdio"],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def desktop(method,params):
        pet.stdin.write(json.dumps(dict(jsonrpc="2.0",id="p",method=method,params=params)).encode()+b"\n")
        pet.stdin.flush()
        return json.loads(pet.stdout.readline())["result"]
    try:
        desktop("initialize",dict(protocol=1,instance="fixture",mode="live",grants=["presentation.suggest","command.explicit","actor.scope"]))
        def command(text):
            return desktop("desktop.request",dict(op="command" if text else "poll",scope=scope,text=text))
        assert "开始监听" in command("监听项目 testing")["notice"]
        call("initialize",{"protocolVersion":"2025-06-18"})
        assert len(call("tools/list",{})["tools"])==5
        health=tool("servant_probe",{})
        assert health.pop("check").startswith("P-") and health.pop("checkUntil")>time.time()
        assert health==dict(ok=True,canSend=True,canFetch=True,rootChecked=False)
        probe("项目诊断 testing","自检通过")
        tool("servant_send",dict(project="different",text="oops"),True)
        probe("发送项目 testing | alpha-08","等待对端读取")
        first=tool("servant_next",{})["message"]
        assert first["body"]=="alpha-08" and tool("servant_next",{})["message"]==first
        probe("发送状态 testing | "+str(first["id"]),"等待对端确认取件")
        tool("servant_ack",dict(id=first["id"]))
        probe("发送状态 testing | "+str(first["id"]),"对端已确认取件")
        assert tool("servant_next",{})["message"] is None
        incoming=tool("servant_send",dict(text="/tools 文档 never | execute"))["queued"]
        assert "never | execute" in command("")["notice"]
        assert command("")=={}
        time.sleep(2.1)
        assert command("")=={}
        probe("项目消息 testing","never | execute")
        assert not (Path(tmp)/"HaiyuePet/tools/output").exists()
        probe("项目消息 different","未授权")
        assert tool("servant_status",dict(id=incoming))["status"]=="queued"
        probe("确认项目 testing | "+str(incoming),"已确认收件")
        assert tool("servant_status",dict(id=incoming))["status"]=="confirmed"
        probe("项目消息 testing","暂无新消息")
        subprocess.run([exe,"--revoke-project",scope,"testing"],check=True)
        tool("servant_next",{},True)
        probe("项目消息 testing","未授权")
        print("PASS MCP stdio, host queue, acknowledgement, data-only input and revocation")
    finally:
        desktop("shutdown",{})
        pet.stdin.close()
        pet.wait(timeout=8)
        peer.stdin.close()
        peer.wait(timeout=8)
