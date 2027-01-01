"""Independent format checks. Optional dependencies are isolated in target/qa."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"target/qa"))
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"target/readers"))
from docx import Document
from openpyxl import load_workbook
from PIL import Image
import struct,io

folder=Path(sys.argv[1])
def one(ext):
    f,=folder.rglob("*."+ext)
    return f

assert [p.text for p in Document(one("docx")).paragraphs]==["测试记录","第一行 & 第二行","验收"]
ws=load_workbook(one("xlsx")).active
assert ws["A3"].data_type=="s" and ws["B2"].value==2 and ws.freeze_panes=="A2"
png=Image.open(one("png"))
assert max(png.size)>300 and png.convert("RGB").getcolors(5) is None
data=one("avi").read_bytes()
movi=data.index(b"movi")
idx=data.rindex(b"idx1")
assert data[:4]==b"RIFF" and data[8:12]==b"AVI " and len(data)==idx+8+40*16
frames=[]
for i in range(40):
    tag,flags,offset,length=struct.unpack_from("<4sIII",data,idx+8+16*i)
    pos=movi+offset
    assert tag==data[pos:pos+4]==b"00dc"
    im=Image.open(io.BytesIO(data[pos+8:pos+8+length]))
    assert im.size==png.size
    frames.append(im.tobytes())
assert frames[0]!=frames[-1]
print("PASS Word, Excel, PNG and 40 changing MJPEG frames")

try:
    from imageio_ffmpeg import get_ffmpeg_exe
except ImportError:
    pass
else:
    import subprocess
    raw=subprocess.check_output([get_ffmpeg_exe(),"-v","error","-i",str(one("avi")),"-vf","scale=160:90","-pix_fmt","rgb24","-f","rawvideo","pipe:1"])
    size=160*90*3
    assert len(raw)==40*size and raw[:size]!=raw[-size:]
    print("PASS independent FFmpeg decode")
