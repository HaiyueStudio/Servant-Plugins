"""Exercise only explicitly allowed, local guide examples in an empty preview profile."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile
from xml.etree import ElementTree

BASE = Path(__file__).resolve().parents[1]
DIST = BASE/'dist'
ROUTES = {'鲸屿制造':'whale-maker', '大肥鱼':'dafeiyu', '潮汐救援':'tide-rescue'}
WRITERS = {'周报','会议纪要','文档','预算','表格','待办表','柱状图','折线图'}
QUERIES = {'配对项目','当前范围','帮助','字数统计','工具目录','最近成果','项目授权','提取待办'}


def check(root):
    env = dict(os.environ,LOCALAPPDATA=str(root))
    host = root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parent/'Servant/target/release/haiyue-pet.exe',host)
    catalog = DIST/'catalog.json'
    items = json.loads(catalog.read_bytes())['plugins']

    def ps(entry,*args):
        subprocess.run(['pwsh','-NoProfile','-File',entry,*args],env=env,timeout=35,check=True)

    ps(BASE/'tools/guide.ps1','-Verify')
    for plugin in ('tools','play'):
        item, = [i for i in items if i['id']==plugin]
        package = DIST/item['file']
        assert sha256(package.read_bytes()).hexdigest()==item['sha256']
        with ZipFile(package) as archive:
            archive.extractall(root)
        ps(root/plugin/'tools/register.ps1','Install')

    mgr = root/'play/tools/adapters.ps1'
    ps(mgr,'Connect','-Catalog',catalog,'-Sha256',sha256(catalog.read_bytes()).hexdigest())
    for slug in ROUTES.values():
        ps(mgr,'Install',slug)
    cards = json.loads((BASE/'tools/guide.json').read_bytes())
    examples = dict.fromkeys(s for card in cards for s in card['examples'])
    launches = set()
    checked = set()
    checks = {'配对项目':'核对码','当前范围':'whale/fixture','字数统计':'非空白字符','帮助':'工具目录',
              '工具目录':'最近成果','项目授权':'还没有项目授权','提取待办':'向设计组确认插图',
              '自迭代游戏':'已采用','学习报告':'学习报告','陪玩习惯':'学习已关闭','复盘帮助':'评测图'}
    for line in examples:
        first, query = line.split(' ',1)
        action = query.split(' ',1)[0]
        if first=='/play':
            if query in {'陪我玩'+title for title in ROUTES}:
                launches.add(query[3:])
                continue
            assert query in {'学习报告','陪玩习惯','复盘帮助','学习报告 潮汐救援','自迭代游戏 潮汐救援'}
        else:
            assert first=='/tools' and action in WRITERS|QUERIES
            if action=='配对项目':
                assert query=='配对项目 work'
        response = subprocess.check_output([host,'--extension-test',first[1:],query],env=env,timeout=30,encoding='utf-8')
        assert response.startswith(f'PASS {first[1:]} active=false '),response
        if action=='最近成果':
            expected={'全部':'共 8 份','文档':'共 3 份','表格':'共 5 份','截图':'暂无这类','录屏':'暂无这类','资料包':'暂无这类'}[query.split()[1]]
        elif action in WRITERS:
            expected='已生成'
        else:
            expected=checks[action]
        assert expected in response,(query,response)
        checked.add(action)
        print('EXAMPLE',action,'verified',flush=True)
    assert launches==set(ROUTES) and WRITERS|QUERIES <= checked
    output=root/'HaiyuePet/tools/output'
    charts=0
    for suffix,number,part in [('docx',3,'word/document.xml'),('xlsx',5,'xl/worksheets/sheet1.xml')]:
        files=list(output.rglob('*.'+suffix))
        assert len(files)==number
        for file in files:
            with ZipFile(file) as archive:
                assert archive.testzip() is None
                assert len(ElementTree.fromstring(archive.read(part)))>0
                for name in archive.namelist():
                    if name.startswith('xl/charts/chart') and name.endswith('.xml'):
                        assert len(ElementTree.fromstring(archive.read(name)))>0
                        charts+=1
        print('GENERATED',suffix,len(files))
    assert charts==2
    # Package precisely the eight example documents, using a different order
    # from the recent view. Verify the entries byte for byte through the host.
    originals=sorted(list(output.rglob('*.docx'))+list(output.rglob('*.xlsx')))
    listed=subprocess.check_output([host,'--extension-test','tools','最近成果'],env=env,timeout=20,encoding='utf-8')
    ids=[p.stem[-10:] for p in originals]
    assert len(ids)==8 and all(i in listed for i in ids)
    text=subprocess.check_output([host,'--extension-test','tools','打包成果 '+','.join(ids)],env=env,timeout=25,encoding='utf-8')
    ident=re.search(r'已生成资料包 (z[0-9a-f]{10})',text)[1]
    package,=output.rglob('*'+ident[1:]+'.zip')
    with ZipFile(package) as archive:
        names=[f'{index:02}-{src.stem[-10:]}{src.suffix}' for index,src in enumerate(originals,1)]
        assert archive.namelist()==names
        for name,src in zip(names,originals,strict=True):
            assert archive.read(name)==src.read_bytes()
    summary=subprocess.check_output([host,'--extension-test','tools','核对成果 '+ident],env=env,timeout=20,encoding='utf-8')
    assert re.findall(r'\d+\. ([0-9a-f]{10}) ',summary)==ids
    print('PASS native package and ordered receipt for all eight independently verified guide results')
    print(f'PASS {len(cards)} guide topics, {len(examples)-len(launches)} native commands, 3 game names, 8 Office files, 2 charts')
    for plugin in ('tools','play'):
        ps(root/plugin/'tools/register.ps1','Uninstall')


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with TemporaryDirectory(prefix='servant-guide-') as tmp:
        check(Path(tmp))
