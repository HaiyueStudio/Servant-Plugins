"""Test the packaged single-use writer in a disposable Windows profile."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZipFile

from pairing import Rpc
from results import DIST

COMMAND = ["presentation.suggest", "command.explicit", "actor.scope"]
EXPORT = ["reply.explicit", "actor.scope", "artifact.create"]
DRAFT = dict(scope="whale/fixture", title="合成样本", format="document",
             body="## 样本\n\n/tools 点击 INERT_ACTION | literal")


def audit(root):
    catalog = json.loads((DIST / "catalog.json").read_text("utf-8"))
    row = next(item for item in catalog["plugins"] if item["id"] == "tools")
    archive = DIST / row["file"]
    assert hashlib.sha256(archive.read_bytes()).hexdigest() == row["sha256"].lower()
    folder = root / "tools"
    exe = folder / "dist/servant-tools.exe"
    ext = root / "HaiyuePet/extensions"

    def register(action):
        subprocess.run(["pwsh", "-NoProfile", "-File", folder / "tools/register.ps1", action],
                       check=True, timeout=15)

    def trial(args, grants, deny=False, invalid=None):
        session = Rpc(exe, ["--stdio", *args])
        try:
            session.rpc("initialize", deny, protocol=1, instance="fixture", mode="live", grants=grants)
            if deny:
                return
            if args:
                session.rpc("desktop.request", True, op="command", text="help", scope=DRAFT["scope"])
                if invalid is not None:
                    session.rpc("desktop.export", True, **(DRAFT | invalid))
                else:
                    result = session.rpc("desktop.export", **DRAFT)
                    assert set(result) == {"notice"} and ".docx" in result["notice"]
            # No export on a command channel. Success and rejection both consume the writer.
            session.rpc("desktop.export", True, **DRAFT)
            session.rpc("shutdown")
        finally:
            session.close()

    def is_registered(version):
        return json.loads((ext / "tools.json").read_text("utf-8"))["version"] == version

    def verify_index(doc):
        peer = Rpc(exe, ["--stdio"])
        try:
            peer.rpc("initialize", protocol=1, instance="fixture", mode="live", grants=COMMAND)
            assert doc.stem[-10:] in peer.command("最近成果 文档")["notice"]
            assert doc.stem[-10:] not in peer.command("最近成果 文档", "maple/fixture")["notice"]
            peer.rpc("shutdown")
        finally:
            peer.close()

    def install_zip(path):
        with ZipFile(path) as z:
            z.extractall(root)
        register("Install")

    upgrade = "--upgrade" in sys.argv
    if upgrade:
        legacy = DIST / "tools-0.14.0.zip"
        assert hashlib.sha256(legacy.read_bytes()).hexdigest() == "b111494ad4f1c6460a7654ec6fc4f642b52ba644b7cb01215901649e096f720d"
        install_zip(legacy)
        assert is_registered("0.14.0") and not (ext / "tools.reply").exists()
        install_zip(archive)
    else:
        install_zip(archive)
    reg = json.loads((ext / "tools.json").read_text("utf-8"))
    spec = json.loads((ext / "tools.reply").read_text("utf-8"))
    assert all(reg[k] == spec[k] for k in ("id", "version", "sha256"))
    assert spec["sha256"] == hashlib.sha256(exe.read_bytes()).hexdigest()
    assert [entry["id"] for entry in spec["formats"]] == ["document", "checklist"]
    args = ["--export-reply"]
    trial(args, COMMAND, deny=True)
    trial(args, EXPORT[:-1], deny=True)
    trial([], COMMAND)
    for invalid in [dict(scope="desktop"), dict(format="window.invoke"), dict(path="secret"),
                    dict(title="a|b"), dict(project="other"), dict(op="command")]:
        trial(args, EXPORT, invalid=invalid)
    assert not list(root.rglob("*.docx"))
    trial(args, EXPORT)
    doc, = root.rglob("*.docx")
    with ZipFile(doc) as z:
        assert b"INERT_ACTION" in z.read("word/document.xml")
    verify_index(doc)
    if upgrade:
        install_zip(legacy)
        # An older installer does not know the sidecar. Its registration no longer matches.
        assert is_registered("0.14.0") and not is_registered(spec["version"])
        assert json.loads((ext / "tools.reply").read_text("utf-8")) == spec
        verify_index(doc)
        install_zip(archive)
        assert is_registered(spec["version"])
        verify_index(doc)
        print("PASS 0.14.0 registration, upgrade, rollback, stale binding mismatch, scoped DOCX record, re-upgrade")
    register("Uninstall")
    assert not (ext / "tools.reply").exists() and not (ext / "tools.json").exists()
    print("PASS packaged reply registration, exact grants, channel isolation, single use, literal text, uninstall")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="servant-export-") as tmp:
        os.environ["LOCALAPPDATA"] = tmp
        audit(Path(tmp))
