"""Reopen real OOXML, check consent and verify fresh outputs with independent parsers."""
from datetime import date, datetime
from pathlib import Path
import hashlib
import json
import os
import xml.etree.ElementTree as ET
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

from tool_api import BASE, OWNER, OTHER, artifact, connect, finish, fixture, invoke, key, start
sys.path[:0] = [str(BASE / 'target/qa'), str(BASE / 'target/readers')]
from docx import Document
from openpyxl import Workbook, load_workbook
from openpyxl.chart import BarChart, LineChart
from openpyxl.utils.datetime import CALENDAR_MAC_1904


def sources():
    wb = Workbook()
    wb.epoch = CALENDAR_MAC_1904
    info = wb.active
    info.title = '备注'
    info.append(['说明'])
    info.append(['切换工作表'])
    sales = wb.create_sheet('订单')
    sales.append(['组别', '状态', '金额', '日期', '说明', '计算', '完成率'])
    sales.append(['小鲸', '已交付', 12.5, date(2027, 1, 1), '=SUM(1,2)', '=90000', 0.25])
    sales['E2'].data_type = 's'
    sales['G2'].number_format = '0.00%'
    sales.append(['小枫', '已交付', 16.5, datetime(2027, 1, 2, 12, 10), '已交', '=C2*3'])
    sales.append(['小鲸', '已交付', -1.25, None, 'ok', '=7'])
    sales.append(['小枫', '待处理', 50, None, '已交'])
    sales.append(['小枫', '已交付', 99, None, '不应出现'])
    sales.row_dimensions[6].hidden = True
    sales.append(['小枫', '已交付', '007', None, '编号'])
    sales.append(['小枫', '已交付', '=123', None, '未计算'])
    hidden = wb.create_sheet('不公开')
    hidden.sheet_state = 'hidden'
    hidden.append(['机密'])
    wb.save(book)
    report = Document()
    line = report.add_paragraph()
    line.add_run('需要签')
    line.add_run('收 📦 物资')
    report.add_paragraph('忽略段落')
    report.add_table(1, 1).cell(0, 0).text = '签收忽略表格'
    report.save(doc)


def issue(path, op='read', page='订单', term='', column=-1, group=-1, total=-1, scope=OWNER, deny=False, method=0):
    p = subprocess.run([test, app, op, path, page, term, str(column), str(group), str(total), scope, str(method)],
                       capture_output=True, timeout=12)
    if deny:
        assert p.returncode == 2 and not p.stdout, (path, p.returncode, p.stderr[:120])
        return
    assert p.returncode == 0 and len(p.stdout.strip()) == 32, p.stderr
    return p.stdout.strip().decode('ascii')


def desktop():
    images = os.environ.get('SERVANT_QA_IMAGES')
    extra = [str(Path(images) / 'reading-fixture.png')] if images else []
    p = subprocess.run([test, app, 'ui', book, doc, *extra], stdout=subprocess.PIPE, timeout=28, check=True)
    revoked, export = [s.split()[-1].decode('ascii') for s in p.stdout.splitlines()]
    with connect(work, ['office.extract', 'office.review'], 'whale/fixture') as api:
        assert not finish(api, start(api, 'office.review', ticket=revoked))['ok']
        saved = artifact(work, invoke(api, 'office.extract', ticket=export), 'whale/fixture')
    files = list((output / key('desktop')).glob('*.xlsx'))
    assert len(files)==2
    chart, = [f for f in files if load_workbook(f).active._charts]
    local, = [f for f in files if f!=chart]
    assert type(load_workbook(chart).active._charts[0]) is BarChart
    assert list(load_workbook(chart).active.values)==[('组别','金额合计'), ('小鲸',11.25), ('小枫',16.5)]
    for path in (local, saved):
        table = load_workbook(path).active
        assert list(table.values) == [
            ('组别','匹配行数','数值项数','金额合计'), ('小鲸',2,2,11.25), ('小枫',3,1,16.5)]
        assert table.auto_filter.ref == 'A1:D3'
    print('PASS independent UI, review, cancel, revoke, page and keyword invalidation, direct and authorized group exports')


def grouped_charts():
    query=dict(term='已交',column=1,group=0)
    issue(book,'linechart',deny=True)
    issue(book,'statschart',deny=True,**query)
    issue(book,'columnchart',total=5,deny=True,**query)
    issue(book,'columnchart',group=5,deny=True)
    issue(book,'columnchart',group=0,term='待处理',deny=True)
    with connect(work,['office.extract']) as api:
        invalid=issue(book,'swapped',**query)
        reply=finish(api,start(api,'office.extract',ticket=invalid))
        assert not reply['ok'] and '预览不一致' in reply['error']['message']
        for name, cls, total, metric, data in [('columnchart',BarChart,2,'金额合计',[11.25,16.5]),
                                               ('linechart',LineChart,-1,'匹配行数',[2,3])]:
            ticket=issue(book,name,total=total,**query)
            info=invoke(api,'office.extract',ticket=ticket)
            assert (info['categories'],info['series'],info['chart'])==(2,1,name)
            assert '小鲸' not in str(info) and '订单' not in str(info)
            saved=artifact(work,info)
            assert not finish(api,start(api,'office.extract',ticket=ticket))['ok']
            with ZipFile(saved) as z:
                xml=''.join(z.read(f).decode('utf-8-sig') for f in z.namelist())
                for private in ('已交','不应出现','用户编号','采购明细','未计算','订单','90000','待处理','机密'):
                    assert private not in xml
            ws=load_workbook(saved).active
            assert list(ws.values)==[('组别',metric),('小鲸',data[0]),('小枫',data[1])]
            plot,=ws._charts
            assert type(plot) is cls and [pt.v for pt in plot.series[0].val.numRef.numCache.pt]==data
    before=set(output.rglob('*.xlsx'))
    ticket=issue(book,'columnchart',scope='whale/fixture',total=2,**query)
    notice=subprocess.check_output([host,'--extension-test','tools','导出筛选 '+ticket],timeout=12,encoding='utf-8')
    assert '柱状图' in notice and '已生成' in notice and all(s not in notice for s in ['小鲸','小枫','已交','金额合计',ticket])
    saved,=set(output.rglob('*.xlsx'))-before
    assert type(load_workbook(saved).active._charts[0]) is BarChart
    with connect(work,['office.review']) as api:
        view=invoke(api,'office.review',ticket=issue(saved,page='源数据',total=1))
        assert view['total']=='27.75' and view['rows']==2
    print('PASS scoped native chart export and explicit re-open without cache duplication')
    print('PASS group chart projection, source privacy, typed aggregation, chart binding, rejected replay, stats and incomplete groups')


def compatibility():
    if '--legacy-charts' not in sys.argv:
        return
    cache=BASE.parents[1]/'dist/tools-0.9.0.zip'
    if hashlib.sha256(cache.read_bytes()).hexdigest()!='ad890db8e262eead64a4afdfd944af0c453db59cf83580a62b4f493741e3fe9e':
        raise ValueError("Expected pinned local 0.9.0 archive")
    legacy=work/'LegacyOffice.exe'
    with ZipFile(cache) as z:
        legacy.write_bytes(z.read('tools/dist/ServantOffice.exe'))
    for op in ['columnchart','linechart','export']:
        # Same two-cell count projection in the older version. The chart-specific
        # stamp must still prevent a silent fallback to a plain table.
        before=set(output.rglob('*.xlsx'))
        ticket=issue(book,op,term='已交',column=1,group=0)
        req=json.dumps(dict(v=1,op='extract',arg=ticket,scope=OWNER)).encode()
        p=subprocess.run([legacy,'--tool'],input=req,stdout=subprocess.PIPE,timeout=12)
        reply=json.loads(p.stdout)
        if op=='export':
            assert p.returncode==0 and reply['ok'], reply
            saved,=set(output.rglob('*.xlsx'))-before
            assert list(load_workbook(saved).active.values)==[('组别','匹配行数'),('小鲸',2),('小枫',3)]
        else:
            assert p.returncode==1 and '预览不一致' in reply['message'] and not reply['ok'],reply
            assert before==set(output.rglob('*.xlsx'))
    print('PASS real 0.9.0 rejects both chart projections and accepts a plain count export')


def readback():
    with connect(work, ['office.review', 'office.extract']) as api:
        request = dict(term='已交', column=1, total=2)
        data = invoke(api, 'office.review', ticket=issue(book, **request))
        assert (data['rows'], data['matched'], data['numeric'], data['skipped'], data['total']) == (6, 5, 3, 2, '27.75'), data
        assert '2027-01-01' in data['text'] and '12:10:00' in data['text']
        assert '=SUM(1,2)' in data['text'] and '25.00%' in data['text']
        assert not any(s in data['text'] for s in ['不应出现','不公开','机密','90000','待处理','C2*3'])
        stats=invoke(api,'office.review',ticket=issue(book,'stats',**request))
        assert stats['statisticsOnly'] and stats['total']=='27.75' and '27.75' in stats['text']
        assert not any(term in str(stats) for term in ['小鲸','备注','订单','已交','组别','金额','状态','公式'])
        stats=invoke(api,'office.review',ticket=issue(doc,'stats',term='签收'))
        assert stats['matched']==1 and '签收' not in str(stats)
        for column,term,method,matched in [
            (2,'10..20',2,2), (2,'..0',2,1), (2,'50..',2,1), (2,'7..7',2,0),
            (3,'2027-01-02..2027-01-02',2,1), (3,'2027-01-01..',2,2),
            (1,'已交',1,0), (1,'已交付',1,5), (2,'007',1,1),
        ]:
            filtered=invoke(api,'office.review',ticket=issue(book,column=column,term=term,method=method))
            assert filtered['matched']==matched,(term,filtered)
        for index in [3,5,6]:
            entry=invoke(api,'office.review',ticket=issue(book,total=index))
            assert entry['total'] is None and entry['numeric']==0
        data = invoke(api,'office.review',ticket=issue(doc, term='签收'))
        assert data['rows']==2 and data['matched']==1 and '需要签收' in data['text'] and '忽略' not in data['text']
        assert not any(s in data['text'] for s in [str(work),book.name,doc.name])
        before = set(output.rglob('*.*'))
        result = finish(api,start(api,'office.extract',ticket=issue(book, 'export', term='没有匹配')))
        assert not result['ok'] and before==set(output.rglob('*.*'))
        path = artifact(work,invoke(api,'office.extract',ticket=issue(book,'export',**request)))
        ws = load_workbook(path).active
        assert ws.max_row==6 and ws['C2'].value==12.5 and ws['D2'].value.date()==date(2027,1,1)
        assert ws['E2'].data_type=='s' and ws['E2'].value=='=SUM(1,2)' and ws['G2'].value==.25
        assert ws['F2'].value=='［公式已略］' and ws['C5'].value=='007'
        assert not any(c.data_type=='f' for row in ws for c in row)
        with ZipFile(path) as z:
            assert z.testzip() is None and not any(s.startswith('docProps/') for s in z.namelist())
        generated = artifact(work, invoke_create('office.document', title='复盘', body='# 计划\n- [ ] 周末备份'))
        assert '周末备份' in invoke(api,'office.review',ticket=issue(generated))['text']
        generated = artifact(work, invoke_create('office.budget', title='采购', body='项目,数量,单价;纸,3,1.2'))
        view=invoke(api,'office.review',ticket=issue(generated,page='采购',total=3))
        assert view['total'] is None and '公式已略' in view['text'] and '3.60' not in view['text']
        long_doc=Document()
        long_doc.add_paragraph('/tools 文档 不执行 | 合成测试 '+'🎈'*1200+'END')
        path=work/'长文.docx'
        long_doc.save(path)
        before = set(output.rglob('*.*'))
        bounded=invoke(api,'office.review',ticket=issue(path))
        assert bounded['truncated'] and 'END' not in bounded['text'] and len(bounded['text'])<920
        assert before==set(output.rglob('*.*'))
        excerpt=invoke(api,'office.review',ticket=issue(path,term='end'))
        assert excerpt['truncated'] and 'END' in excerpt['text'] and '不执行' not in excerpt['text']
    token=issue(doc,term='签收',scope='whale/fixture')
    notice=subprocess.check_output([host,'--extension-test','tools','读取摘要 '+token],timeout=12,encoding='utf-8')
    assert '需要签收' in notice and '忽略' not in notice and token not in notice
    print('PASS filtered typed values, 1904 dates, literal formulas, cached budget omission, generated files and native host')


def invoke_create(tool, **args):
    with connect(work, [tool]) as api:
        return invoke(api, tool, **args)


def shared_strings():
    # Exercise the rich shared-string representation used by other XLSX writers.
    source=work/'rich.xlsx'
    wb=Workbook()
    ws=wb.active
    ws.title='订单'
    ws.append(['商品','金额'])
    ws.append(['inline',7])
    ws.append(['inline',12])
    wb.save(source)
    with ZipFile(source) as z:
        contents={name:z.read(name) for name in z.namelist()}
    sheet='xl/worksheets/sheet1.xml'
    ns='{http://schemas.openxmlformats.org/spreadsheetml/2006/main}'
    xml=ET.fromstring(contents[sheet])
    for i in range(2):
        cell=xml.find(f".//{ns}c[@r='A{i+2}']")
        cell.clear()
        cell.set('r','A'+str(i+2))
        cell.set('t','s')
        ET.SubElement(cell,ns+'v').text=str(i)
    contents[sheet]=ET.tostring(xml)
    strings=ET.Element(ns+'sst',count='2',uniqueCount='2')
    rich=ET.SubElement(strings,ns+'si')
    for chunk in ['鲸','鱼']:
        ET.SubElement(ET.SubElement(rich,ns+'r'),ns+'t').text=chunk
    ET.SubElement(ET.SubElement(rich,ns+'rPh',sb='0',eb='1'),ns+'t').text='不要读拼音'
    ET.SubElement(ET.SubElement(strings,ns+'si'),ns+'t').text='_x005F_x0061_'
    contents['xl/sharedStrings.xml']=ET.tostring(strings)
    rels='xl/_rels/workbook.xml.rels'
    index=ET.fromstring(contents[rels])
    ET.SubElement(index,'{http://schemas.openxmlformats.org/package/2006/relationships}Relationship',
                  Id='strings',Type='http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings',
                  Target='sharedStrings.xml')
    contents[rels]=ET.tostring(index)
    types=ET.fromstring(contents['[Content_Types].xml'])
    ET.SubElement(types,'{http://schemas.openxmlformats.org/package/2006/content-types}Override',
                  PartName='/xl/sharedStrings.xml',
                  ContentType='application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml')
    contents['[Content_Types].xml']=ET.tostring(types)
    def write():
        with ZipFile(source,'w') as z:
            for name,content in contents.items():
                z.writestr(name,content)
    write()
    assert load_workbook(source).active['A2'].value=='鲸鱼'
    with connect(work,['office.review']) as api:
        data=invoke(api,'office.review',ticket=issue(source,total=1))
        assert data['total']=='19' and '鲸鱼' in data['text'] and '拼音' not in data['text']
        assert '_x0061_' in data['text']
    parent=xml.find(f".//{ns}c[@r='B2']")
    parent.insert(0,ET.Element(ns+'f',t='array',ref='B2:B3'))
    contents[sheet]=ET.tostring(xml)
    write()
    issue(source,deny=True)
    print('PASS rich shared strings, escaped underscores, phonetic runs excluded, array formulas refused')


def permissions():
    before=set(output.rglob('*.*'))
    stolen=issue(book)
    with connect(work,['office.review'],OTHER) as api:
        bad=finish(api,start(api,'office.review',ticket=stolen))
        assert '范围不匹配' in bad['error']['message']
    with connect(work,['office.review','office.extract']) as api:
        for ticket in (stolen,issue(book,'expire'),issue(book,'export')):
            assert not finish(api,start(api,'office.review',ticket=ticket))['ok']
        assert not finish(api,start(api,'office.extract',ticket=issue(book)))['ok']
        assert api('call',tool='office.review',input=dict(ticket=str(doc)))['error']['code']=='invalid_input'
        mismatch=finish(api,start(api,'office.review',ticket=issue(book,'mismatch')))
        assert '预览不一致' in mismatch['error']['message']
        ticket=issue(book)
        invoke(api,'office.review',ticket=ticket)
        assert not finish(api,start(api,'office.review',ticket=ticket))['ok']
        changed=work/'changed.xlsx'
        shutil.copyfile(book,changed)
        code=issue(changed,'export')
        changed.write_bytes(b'changed')
        bad=finish(api,start(api,'office.extract',ticket=code))
        assert '文件已变化' in bad['error']['message']
        shutil.copyfile(book,changed)
        code=issue(changed)
        changed.unlink()
        bad=finish(api,start(api,'office.review',ticket=code))
        assert not bad['ok'] and 'changed.xlsx' not in str(bad) and str(work) not in str(bad)
    assert before==set(output.rglob('*.*'))
    print('PASS statistics privacy, stale preview, removed file, no raw path, separate read and export grants, wrong actor, expiry, replay, changed source and no side effects')


def invalid():
    issue(book,page='不公开',deny=True)
    issue(book,column=999,deny=True)
    for term in ['1..-1','1.5..2027-10-10','..','..1..','2027-02-29..']:
        issue(book,column=2,term=term,method=2,deny=True)
    path=work/'bad.xlsx'
    for mutate in [
        lambda ws:ws.merge_cells('A1:B1'),
        lambda ws:setattr(ws.column_dimensions['B'],'hidden',True),
        lambda ws:setattr(ws.protection,'sheet',True),
        lambda ws:ws.__setitem__('B1','=2+3'),
        lambda ws:ws.__setitem__('A2',1e18),
    ]:
        wb=Workbook()
        ws=wb.active
        ws.title='订单'
        ws.append(['标题','名称'])
        ws.append([1,'样本'])
        mutate(ws)
        wb.save(path)
        issue(path,deny=True)
    for name,body in [
        ('xl/extra.xml',b'<!DOCTYPE p><p/>'),
        ('xl/_rels/x.rels',b'<Relationships><Relationship TargetMode="External"/></Relationships>'),
        ('xl/embeddings/object.xml',b'<p/>'),
        ('../outside.xml',b'<p/>'),
        ('xl/big.png',b'0'*(12*1024*1024+1)),
    ]:
        shutil.copyfile(book,path)
        with ZipFile(path,'a',compression=ZIP_DEFLATED) as z:
            z.writestr(name,body)
        issue(path,deny=True)
    hidden=Document()
    hidden.add_paragraph().add_run('never visible').font.hidden=True
    secret=work/'hidden.docx'
    hidden.save(secret)
    issue(secret,deny=True)
    assert not list(output.rglob('*.tmp'))
    print('PASS rejected hidden, protected, malformed, oversized and active content')


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Tests require assertions')
    with TemporaryDirectory(prefix='servant-readonly-') as tmp:
        work=Path(tmp)
        os.environ['LOCALAPPDATA']=tmp
        host=work/'HaiyuePet.exe'
        shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',host)
        version=json.loads((BASE/'package.json').read_text('utf-8'))['version']
        with ZipFile(BASE.parents[1]/'dist'/('tools-'+version+'.zip')) as z:
            z.extractall(work)
        subprocess.run(['pwsh','-NoProfile','-File',work/'tools/tools/register.ps1','Install'],check=True)
        test,_=fixture(work,'Reading')
        app=work/'tools/dist/ServantOffice.exe'
        output=work/'HaiyuePet/tools/output'
        book=work/'采购明细.xlsx'
        doc=work/'确认记录.docx'
        sources()
        original=(book.read_bytes(),doc.read_bytes())
        desktop()
        grouped_charts()
        compatibility()
        readback()
        shared_strings()
        permissions()
        invalid()
        assert original==(book.read_bytes(),doc.read_bytes())
        print('PASS untouched originals')
