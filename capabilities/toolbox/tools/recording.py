"""Unprivileged QA. Only the separately launched synthetic fixture issues tickets."""
from pathlib import Path
import sys, json, subprocess, time, struct

work=Path(sys.argv[1])
exe=work/"tools/dist/servant-tools.exe"
root=work/"HaiyuePet/tools/output"
client=subprocess.Popen([exe,"--stdio"],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
serial=0
def request(op,p):
    global serial
    serial+=1
    client.stdin.write(json.dumps(dict(jsonrpc="2.0",method=op,id=str(serial),params=p)).encode()+b"\n")
    client.stdin.flush()
    payload=json.loads(client.stdout.readline())
    assert "result" in payload
    return payload["result"]
def call(text="",scope="maple/recording-fixture"):
    return request("desktop.request",dict(op="command" if text else "poll",text=text,scope=scope))
def start(key):
    code=(work/(key+".txt")).read_text()
    assert call("录屏 "+code).get("active")
def finish():
    deadline=time.monotonic()+10
    while time.monotonic()<deadline:
        reply=call()
        if not reply.get("active"):
            return reply.get("notice","")
        time.sleep(.04)
    raise TimeoutError("recording did not finish")
def verify(message,fps,low,high):
    path=Path(message.split("  ")[-1])
    assert path.is_file(),message
    avi=path.read_bytes()
    total=struct.unpack_from("<I",avi,avi.index(b"avih")+8+16)[0]
    stream=struct.unpack_from("<I",avi,avi.index(b"strh")+8+32)[0]
    rate=struct.unpack_from("<I",avi,avi.index(b"strh")+8+24)[0]
    index=struct.unpack_from("<I",avi,avi.rindex(b"idx1")+4)[0]//16
    assert total==stream==index and rate==fps and low<=total<=high,(total,stream,rate,index)
    print("PASS complete AVI",total,"frames",rate,"fps")
try:
    request("initialize",dict(protocol=1,instance="qa",mode="live",grants=["presentation.suggest","command.explicit","actor.scope"]))
    assert "当前没有" in call("停止录屏")["notice"]
    start("short")
    assert "其他工具暂不可用" in call("截图 000")["notice"]
    verify(finish(),12,24,24)
    start("stop")
    time.sleep(1.5)
    assert call("录屏状态")["active"]
    assert "正在停止" in call("停止录屏")["notice"]
    msg=finish()
    assert "提前停止" in msg,msg
    verify(msg,10,3,35)
    for key in ("overflow","locked"):
        start(key)
        assert "无效的录像时长或帧率" in finish()
    msg=call("截图 "+(work/"crop.txt").read_text())["notice"]
    assert "已保存截图" in msg,msg
    saved=Path(msg.split(" ",1)[1]).read_bytes()
    assert struct.unpack_from(">II",saved,16)==(212,154)
    start("cropvideo")
    msg=finish()
    verify(msg,8,8,8)
    avi=Path(msg.split("  ")[-1]).read_bytes()
    assert struct.unpack_from("<II",avi,avi.index(b"avih")+8+32)==(212,154)
    print("PASS scoped PNG and MJPEG regions 212x154")
    n=len(list(root.rglob("*.avi")))
    start("changed")
    time.sleep(.8)
    (work/"resize").touch()
    assert "尺寸变化" in finish()
    assert "尺寸变化" in call("截图 "+(work/"cropresize.txt").read_text())["notice"]
    assert len(list(root.rglob("*.avi")))==n
    assert not list(root.rglob("*.tmp"))
    print("PASS duration bounds, invalid fps, interrupted resize, no temporary residue")
    start("replay")
    deadline=time.monotonic()+3
    while not list(root.rglob("*.tmp")):
        assert time.monotonic()<deadline, "missing active stream"
        time.sleep(.03)
    time.sleep(.3)
    client.kill()
    client.wait(timeout=3)
    deadline=time.monotonic()+2
    while list(root.rglob("*.tmp")):
        assert time.monotonic()<deadline, "orphaned foreground recorder"
        time.sleep(.03)
    assert len(list(root.rglob("*.avi")))==n
    print("PASS terminated requester discards partial recording")
finally:
    if client.poll() is None:
        request("shutdown",{})
    client.stdin.close()
    client.wait(timeout=10)
