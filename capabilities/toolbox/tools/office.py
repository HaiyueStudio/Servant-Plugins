"""Local, synthetic end-to-end Office checks against the packaged toolkit and native host."""
from pathlib import Path
from datetime import datetime
from zipfile import ZipFile
import os
import sys
import json
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET

base = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(base / "target/qa"))
sys.path.insert(0, str(base / "target/readers"))
from docx import Document
from openpyxl import Workbook, load_workbook

host_source = Path(sys.argv[1]) if len(sys.argv) > 1 else base.parents[2] / "Servant/target/release/haiyue-pet.exe"
version = json.loads((base / "package.json").read_text("utf-8"))["version"]
temp = tempfile.TemporaryDirectory(prefix="servant-office-")
work = Path(temp.name)
output = work / "HaiyuePet/tools/output"
os.environ["LOCALAPPDATA"] = temp.name
host = work / "HaiyuePet.exe"
exe = work / "tools/dist/ServantOffice.exe"


def validate_package(path):
    with ZipFile(path) as z:
        assert z.testzip() is None
        assert len(z.namelist()) == len(set(z.namelist()))
        for part in z.namelist():
            assert not part.lower().endswith(".bin")
            if part.lower().endswith((".jpeg",".jpg",".png")):
                continue
            root = ET.fromstring(z.read(part))
            if part.endswith(".rels"):
                assert all(r.get("TargetMode") != "External" for r in root)


def invoke(command, expect="已生成"):
    before = set(output.rglob("*.*"))
    answer = subprocess.check_output([host, "--extension-test", "tools", command], encoding="utf-8", timeout=15)
    assert expect in answer, answer
    changed = set(output.rglob("*.*")) - before
    if "已生成" not in answer and "已另存副本" not in answer:
        assert not changed, changed
        return None
    path, = changed
    validate_package(path)
    return path


def direct(op, body, error=None):
    request = dict(v=1, op=op, arg="边界 | " + body, scope="maple/fixture")
    response = subprocess.run([exe, "--tool"], input=json.dumps(request,ensure_ascii=False).encode(),
                              stdout=subprocess.PIPE, timeout=10)
    reply = json.loads(response.stdout)
    if error:
        assert response.returncode != 0 and not reply["ok"] and error in reply["message"], reply
        return None
    assert response.returncode == 0 and reply["ok"], reply
    path = Path(reply["message"].split("已生成 ")[1])
    assert path.is_file() and path.is_relative_to(output)
    return path


def exercise_desktop():
    fixture = work / "office-test.exe"
    src = base / "tools/OfficeFixture.cs"
    csc = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    subprocess.run([csc,"/nologo","/codepage:65001","/platform:x64","/r:System.Windows.Forms.dll,System.Drawing.dll",
                    "/out:" + str(fixture), src],check=True, timeout=15)
    good = work / "test.csv"
    good.write_bytes("工号[文本],城市\r\n007,杭州\r\n".encode("utf-8-sig"))
    bad = work / "invalid.txt"
    bad.write_bytes(b"\xff\x00\x01")
    images = [os.environ["SERVANT_QA_IMAGES"]] if os.environ.get("SERVANT_QA_IMAGES") else []
    subprocess.run([fixture, exe, good, bad, *images], check=True, timeout=20, stdout=subprocess.DEVNULL)
    docs = list(output.rglob("*.docx"))
    sheets = list(output.rglob("*.xlsx"))
    assert len(docs) == 3 and len(sheets) == 2
    for path in docs + sheets:
        validate_package(path)
    assert any(len(Document(path).tables) == 1 for path in docs)
    assert any(load_workbook(path, data_only=True).active["D5"].value == 73.8 for path in sheets)
    print("PASS standalone Office UI, 5 template previews and saves, UTF-8 import and binary refusal")


def check_word():
    doc = Document(invoke("文档 评审 & 工作 | ## 概览\n- **核对** <标记>\n### 安排\n- [x] 首轮\n- [ ] 下一轮\n"
                          "|代号|时间|\n|---|---|\n|007|**明天**|"))
    assert [p.style.name for p in doc.paragraphs][:4] == ["Title", "Heading 1", "Bullet", "Heading 2"]
    assert doc.paragraphs[2].runs[1].bold and "☑" in doc.paragraphs[4].text
    assert doc.tables[0].cell(1,0).text == "007" and doc.tables[0].cell(1,1).text == "明天"
    assert "PAGE" in doc.sections[0].footer._element.xml
    week = Document(invoke("周报 制作周报 | 完成一期 | 继续开发\n补齐回归 | 无"))
    headings = [p.text for p in week.paragraphs if p.style.name == "Heading 1"]
    assert headings == ["本周进展","下周计划","风险与支持"]
    assert sum(p.text.startswith("☐") for p in week.paragraphs) == 2
    meeting = Document(invoke("会议纪要 周会｜依次验收｜小鲸记录｜日期待定"))
    assert "行动项" in [p.text for p in meeting.paragraphs]
    invoke("会议纪要 周会 | 缺少内容 | 漏项","三个部分")
    print("PASS native Word headings, checklists, emphasis, table, footer, structured reports")


def check_sheet():
    path = invoke('表格 统计/财务 | 工号[文本],日期[日期],比例[百分比],金额[金额],内容,备注,数量\n'
                  '00123,2024-02-29,12.5%,"¥1,024.50","甲,乙，丙;\n""丁""",=1+1,10\n'
                  '+86,2027-01-02,100%,-20.15,未定,1234567890123456,001')
    ws = load_workbook(path).active
    assert ws.title == "统计财务" and ws.auto_filter.ref == "A1:G3"
    assert ws.freeze_panes == "A2" and ws["A2"].value == "00123"
    assert ws["B2"].value == datetime(2024,2,29) and ws["C2"].value == .125
    assert ws["D2"].value == 1024.5 and "¥" in ws["D2"].number_format
    assert ws["E2"].value == '甲,乙，丙;\n"丁"' and ws["E2"].alignment.wrap_text
    assert ws["F2"].data_type == "s" and ws["F2"].value == "=1+1"
    assert ws["G2"].value == 10 and ws["D3"].value == -20.15
    assert ws["A3"].value == "+86" and ws["F3"].value == "1234567890123456" and ws["G3"].value == "001"
    assert ws.row_dimensions[2].height > ws.row_dimensions[3].height
    cost = invoke("预算 春游 | 项目,数量,单价,备注; 饮料,3,2.5,=A2; 纸,1.5,1.01,无", "9.02")
    ws = load_workbook(cost).active
    assert ws["D2"].value == "=ROUND(B2*C2,2)" and ws["D4"].value == "=SUBTOTAL(9,D2:D3)"
    assert ws["E2"].data_type == "s" and ws.auto_filter.ref == "A1:E3"
    ws = load_workbook(cost,data_only=True).active
    assert ws["D2"].value == 7.5 and ws["D3"].value == 1.52 and ws["D4"].value == 9.02
    assert direct("sheet", '字段，说明；003，"甲；乙"').parent != path.parent
    ws = load_workbook(direct("sheet",'编号\t内容\t说明\r\n001\t"分号;，, ""abc"""\t空')).active
    assert ws["B2"].value == '分号;，, "abc"'
    tsv=load_workbook(invoke("表格 尾列 | 编号\t说明\n001\t")).active
    assert tsv.max_column==2 and tsv["A2"].value=="001" and not tsv["B2"].value
    print("PASS UTF-8 CSV, TSV, localized separators, dates, identifiers, cached safe budget formulas")


def check_invalid():
    cases = [
        ("sheet",'字段,乙;甲,"未关闭',"结束双引号"),
        ("sheet",'字段,乙;甲,"好"余',"结束双引号"),
        ("sheet","日期[日期];2023-02-29","日期"),
        ("sheet","价格[金额];1.999","金额"),
        ("sheet","完成[百分比];50","百分比"),
        ("sheet","编号[数值];=1+2","数字"),
        ("sheet","a,b;c","列数相同"),
        ("sheet","A\n" + "b\n"*1000,"1000"),
        ("sheet","A;" + "X"*4097,"4096"),
        ("budget","品名,数量,单价;A,0,20","正数"),
        ("budget","项目,数量,单价;A,2,-2","单价"),
        ("budget","项目,数量,单价;B,2,=1+2","数字"),
        ("document","|A|B|\n|---|---|\n|单列|","列数"),
        ("weekly","进展 | 计划","三个部分"),
        ("custom","任意命令","未知操作"),
    ]
    before = set(output.rglob("*.*"))
    for row in cases:
        direct(*row)
    assert set(output.rglob("*.*")) == before
    assert not list(output.rglob("*.tmp"))
    print("PASS",len(cases),"invalid inputs rejected without temporary files")


def check_revisions():
    fixture = work / "office-test.exe"
    def issue(path, action, find, value, mode="normal", deny=False):
        res = subprocess.run([fixture,exe,path,action,find,value,mode],capture_output=True,timeout=10)
        if deny:
            assert res.returncode == 2 and not res.stdout, "unsafe source accepted"
            return
        assert res.returncode == 0, res.stderr
        key = res.stdout.strip().decode("ascii")
        assert len(key)==32
        return "编辑副本 "+key

    src = work / "original.docx"
    doc = Document()
    line = doc.add_paragraph()
    line.add_run("甲方 名").bold = True
    line.add_run("称 已登记。")
    doc.add_paragraph("复核 复核")
    doc.save(src)
    raw = src.read_bytes()
    cmd = issue(src,"replace","名称","编号")
    updated = Document(invoke(cmd, "已另存副本"))
    assert updated.paragraphs[0].text=="甲方 编号 已登记。" and updated.paragraphs[0].runs[0].bold
    assert src.read_bytes()==raw
    invoke(cmd,"已用过")
    appended = Document(invoke(issue(src,"append","","新段落\n第二段"),"已另存副本"))
    assert [p.text for p in appended.paragraphs][-2:]==["新段落","第二段"]
    issue(src,"replace","复核","新",deny=True)
    issue(src,"replace","缺失","新",deny=True)
    for mode,error in [("expire","已过期"),("revoke","已用过")]:
        invoke(issue(src,"append","","补充",mode),error)
    changed = issue(src,"append","","补充")
    doc.add_paragraph("已修改")
    doc.save(src)
    invoke(changed,"来源文件已变化")
    invoke("编辑副本 "+str(src),"复制授权指令")
    print("PASS DOCX across runs, append, unchanged original, replay, expiry, revocation, changed source")

    src = work / "original.xlsx"
    book = Workbook()
    ws = book.active
    ws.append(["名称","数量"])
    ws.append(["咖啡",2])
    ws["B2"].number_format = "#,##0.00"
    book.save(src)
    raw = src.read_bytes()
    copy = invoke(issue(src,"number","B2","3.25"),"已另存副本")
    cell = load_workbook(copy).active["B2"]
    assert cell.value==3.25 and cell.number_format=="#,##0.00"
    literal = invoke(issue(src,"text","A2","=1+1"),"已另存副本")
    assert load_workbook(literal).active["A2"].data_type=="s"
    assert src.read_bytes()==raw
    issue(src,"number","C4","3",deny=True)
    issue(src,"number","B2","=1+1",deny=True)
    ws["C2"]="=1+1"
    book.save(src)
    issue(src,"number","B2","4",deny=True)
    del ws["C2"]
    ws.merge_cells("A1:B1")
    book.save(src)
    issue(src,"number","B2","4",deny=True)
    ws.unmerge_cells("A1:B1")
    ws.protection.sheet=True
    book.save(src)
    issue(src,"number","B2","4",deny=True)
    for key,body in [
        ("xl/vbaProject.bin",b"invalid"),
        ("xl/_rels/foo.rels",b'<Relationships><Relationship TargetMode="External"/></Relationships>'),
        ("xl/evil.xml",b'<!DOCTYPE e><e/>'),
        ("../outside.xml",b"<e/>"),
    ]:
        src.write_bytes(raw)
        with ZipFile(src,"a") as modified:
            modified.writestr(key,body)
        issue(src,"text","A2","hello",deny=True)
    assert not list(output.rglob("*.tmp"))
    print("PASS XLSX existing cells, preserved style, literal text, refusal of formulas, protection and unsafe parts")


if __name__ == "__main__":
    try:
        shutil.copyfile(host_source,host)
        with ZipFile(base.parents[1]/"dist"/("tools-"+version+".zip")) as source:
            source.extractall(work)
        subprocess.run(["pwsh","-NoProfile","-File",work/"tools/tools/register.ps1","Install"],check=True)
        exercise_desktop()
        check_word()
        check_sheet()
        check_invalid()
        check_revisions()
    finally:
        temp.cleanup()
