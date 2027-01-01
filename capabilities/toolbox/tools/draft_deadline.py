"""Run separately when checking the real two-minute foreground draft deadline."""
from pathlib import Path
import os
import re
import subprocess
import tempfile
import time
from contextlib import closing

from pairing import Rpc, base

exe=base/"dist/servant-tools.exe"
actor="maple/fixture"
project="reply-expiry"

def run():
    if not __debug__:
        raise RuntimeError("Assertions are required")
    with tempfile.TemporaryDirectory(prefix="servant-draft-") as temp:
        env={**os.environ,"LOCALAPPDATA":temp}
        key=subprocess.check_output([exe,"--grant-project",actor,project,"both"],env=env,
                                    encoding="ascii",timeout=10).strip()
        with closing(Rpc(exe,["--stdio"],env)) as pet, \
                closing(Rpc(exe,["--project-mcp"],{**env,"SERVANT_PROJECT_KEY":key})) as peer:
            pet.rpc("initialize",protocol=1,instance="expiry",mode="live",
                    grants=["presentation.suggest","command.explicit","actor.scope"])
            peer.rpc("initialize",protocolVersion="2025-06-18")
            target=peer.tool("servant_send",text="synthetic")["queued"]
            assert "synthetic" in pet.command("项目消息 "+project,actor)["notice"]
            review=pet.command(f"回复项目 {project} | #{target} | synthetic-expiry",actor)["notice"]
            confirm,=re.findall(r"/tools (确认发件 reply-expiry \| [A-F0-9]{12})\n取消用",review)
            copy=pet.command(f"来信文档 {project} | #{target}",actor)["notice"]
            save,=re.findall(r"/tools (保存来信 reply-expiry \| [A-F0-9]{12})\n取消用",copy)
            start=time.monotonic()
            assert peer.tool("servant_next")["message"] is None
            while time.monotonic()-start < 121:
                time.sleep(1)
                assert pet.command("",actor)=={}
            result=pet.command(confirm,actor)["notice"]
            assert "没有有效草稿" in result
            assert "请先在当前会话预览来信" in pet.command(save,actor)["notice"]
            assert not list(Path(temp).rglob("*.docx"))
            assert peer.tool("servant_next")["message"] is None
            assert peer.tool("servant_status",id=target)["state"]=="taken"
            print(f"PASS live reply and mail export both expired after {time.monotonic()-start:.1f}s of polls, no delivery, no implicit ack")

if __name__=="__main__":
    run()
