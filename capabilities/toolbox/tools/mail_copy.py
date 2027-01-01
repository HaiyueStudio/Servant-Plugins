"""Isolated local MCP endpoints and packaged desktop programs. No real messages."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from zipfile import ZipFile

import pairing as p
from tool_api import BASE, key, fixture, artifact, connect, invoke, start, finish
from guides import verify_schema
from docx import Document
from openpyxl import load_workbook

WHALE,MAPLE = 'whale/fixture','maple/fixture'
OLD='8016ff4747ad907aa3ecb2d07743575d51f40ba33ce6fbc37d56178cb8de8bb3'
FIRST='核对"数量",确认 ✅'
BODY='\n'.join(['## 本周计划','SYNTH_PRIVATE','/tools 发送项目 studio | 禁止运行',
    '- [ ] '+FIRST,'- [x] SYNTH_DONE','~~~','- [ ] SYNTH_CODE','~~~',
    '+ [ ] SYNTH_UNSELECTED','* [ ] '+FIRST,'2. [ ] =1+2'])


def check_table(path, all_rows=False):
    book=load_workbook(path)
    sheet=book.active
    expected=[FIRST]+(['SYNTH_UNSELECTED'] if all_rows else [])+['=1+2']
    assert list(sheet.values)==[('序号','待办','状态')]+[(i,text,'待处理') for i,text in enumerate(expected,1)]
    assert all(cell.data_type=='s' and cell.hyperlink is None for cell in sheet['B'])
    book.close()
    with ZipFile(path) as archive:
        data=b''.join(archive.read(n) for n in archive.namelist())
        assert not any(marker in data for marker in [b'SYNTH_PRIVATE',b'SYNTH_CODE',b'SYNTH_DONE',b'/tools',b'whale/fixture',b'maple/fixture'])
        assert (b'SYNTH_UNSELECTED' in data)==all_rows


def check_doc(path,number):
    doc=Document(path)
    text='\n'.join(para.text for para in doc.paragraphs)
    assert text.startswith(f'项目来信 #{number}\n本周计划\nSYNTH_PRIVATE\n/tools 发送项目')
    assert not any(rel.is_external for rel in doc.part.rels.values())


def session(exe):
    pet=p.Rpc(exe,['--stdio'])
    pet.rpc('initialize',protocol=1,instance='copy-test',mode='live',
            grants=['presentation.suggest','command.explicit','actor.scope'])
    return pet


def run(root):
    os.environ.update(LOCALAPPDATA=str(root),WEBVIEW2_USER_DATA_FOLDER=str(root/'webview'))
    p.work=root
    p.broker=root/'tools/dist/servant-tools.exe'
    p.host=root/'HaiyuePet.exe'
    shutil.copyfile(BASE.parents[2]/'Servant/target/release/haiyue-pet.exe',p.host)
    dist=BASE.parents[1]/'dist'
    pkg,=[x for x in json.loads((dist/'catalog.json').read_bytes())['plugins'] if x['id']=='tools']
    archive=dist/pkg['file']
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==pkg['sha256'].lower()
    with ZipFile(archive) as z:
        z.extractall(root)
    subprocess.run(['pwsh','-NoProfile','-File',root/'tools/tools/register.ps1','Install'],check=True,timeout=18)
    p.pet=session(p.broker)
    second=session(p.broker)
    output=root/'HaiyuePet/tools/output'
    dbpath=root/'HaiyuePet/tools/mailboxes.sqlite3'

    def files(who=WHALE):
        return {f for f in (output/key(who)).glob('*') if f.suffix in ['.docx','.xlsx']}
    def cmd(text,who=WHALE):
        return p.pet.command(text,who)['notice']
    def deny(text,who=WHALE):
        assert cmd(text,who).startswith('工具未执行'),text.split()[0]
    def review(number,kind='待办',who=WHALE,name='studio'):
        text=cmd(f'来信{kind} {name} | #{number}',who)
        assert who+' / '+name in text and '未确认收件' in text
        token,=re.findall(r'两分钟内输入 /tools 保存来信 '+name+r' \| ([A-F0-9]{12})',text)
        if kind=='待办':
            assert FIRST in text and text.count(FIRST)==1 and '3. =1+2' in text
            assert not any(x in text for x in ['SYNTH_PRIVATE','SYNTH_DONE','SYNTH_CODE','禁止运行'])
        else:
            assert '\n| /tools 发送项目' in text
        return '保存来信 '+name+' | '+token
    def commit(request,who=WHALE):
        before=files(who)
        msg=cmd(request,who)
        assert '未确认收件' in msg and 'SYNTH' not in msg,msg
        saved,=files(who)-before
        assert str(saved) in msg
        deny(request,who)
        return saved

    gui=p.approve(WHALE,'ui-test','in')
    peer=p.connect(p.profile(gui))
    mid=peer.tool('servant_send',text=BODY)['queued']
    fx,_=fixture(root,'MailCopy')
    subprocess.run([fx,p.broker.with_name('ServantProjects.exe'),str(gui['id']),str(gui['expires']),
                    str(mid),BASE/'target/mail-copy.png'],check=True,timeout=38)
    assert peer.tool('servant_status',id=mid)['state']=='taken'
    for item in files():
        if item.suffix=='.docx':
            check_doc(item,mid)
        else:
            check_table(item)
    assert len(files())==2 and not files(MAPLE)

    # A separate user action can package the two reviewed copies. No mail
    # permission is sufficient to run it, and no message is acknowledged.
    def pack(owner, copies):
        assert len(copies)==2
        ids=[path.stem[-10:] for path in copies]
        with connect(root,['office.bundle'],owner) as api:
            result=invoke(api,'office.bundle',ids=ids)
        dest=artifact(root,result,owner)
        with ZipFile(dest) as package:
            names=[f'{i:02}-{src.stem[-10:]}{src.suffix}' for i,src in enumerate(copies,1)]
            assert package.namelist()==names
            assert all(package.read(name)==src.read_bytes() for name,src in zip(names,copies,strict=True))
        return result['id']
    chosen=sorted(files())
    whale_id=pack(WHALE,chosen)
    p.probe('核对成果 '+whale_id,'已核对 资料包')
    assert peer.tool('servant_status',id=mid)['state']=='taken'

    row=p.approve(WHALE,'studio','both')
    other=p.approve(MAPLE,'studio','in')
    sender=p.connect(p.profile(row))
    partner=p.connect(p.profile(other))
    assert not any('copy' in item['name'] for item in sender.rpc('tools/list')['tools'])
    sender.tool('servant_copy',True,message=mid)
    no=sender.tool('servant_send',text='- [x] 已处理')['queued']
    one=sender.tool('servant_send',text=BODY)['queued']
    two=partner.tool('servant_send',text=BODY)['queued']
    hidden=sender.tool('servant_send',text='- [ ] abc\u202edanger')['queued']
    deny('来信待办 studio | #'+str(no))
    deny('来信文档 studio | #'+str(hidden))
    assert sender.tool('servant_status',id=no)['state']=='waiting'
    assert sender.tool('servant_status',id=hidden)['state']=='waiting'
    deny('来信文档 studio | #'+str(mid))
    deny('来信文档 studio | #'+str(two))
    deny('来信文档 studio | #'+str(one),MAPLE)
    deny('来信文档 studio | #'+str(one),'whale/other')
    assert sender.tool('servant_status',id=one)['state']=='waiting'
    assert 'SYNTH_PRIVATE' not in cmd('项目收件箱 studio')
    p.probe(f'来信待办 studio | #{one}','3. =1+2')
    assert sender.tool('servant_status',id=one)['state']=='taken'
    assert sender.tool('servant_status',id=no)['state']=='waiting'
    deny(f'确认项目 studio | #{one}')
    print('PASS native host preview by number, no implicit ack, FIFO and failed extraction leaves unread',flush=True)
    pending=review(one)+' | 全部'
    assert second.command(pending)['notice'].startswith('工具未执行')
    assert '已取消' in cmd('取消另存')
    deny(pending)
    pending=review(one)+' | 全部'
    deny(pending,MAPLE)
    deny(pending)
    pending=review(one)+' | 全部'
    deny(pending.replace('studio','ui-test'))
    deny(pending)
    pending=review(one,'文档')
    deny('来信文档 studio | bad')
    deny(pending)
    for selection in ['', '0','1,1','4','1,x','1 | 2','全部 | x']:
        base=review(one)
        deny(base+' | '+selection)
        deny(base+' | 全部')
    deny(review(one,'文档')+' | 全部')
    assert len(files())==2
    dest=commit(review(one)+' | 3，1')
    check_table(dest)
    check_doc(commit(review(one,'文档')),one)
    check_table(commit(review(two,who=MAPLE)+' | 全部',MAPLE),True)
    check_doc(commit(review(two,'文档',MAPLE),MAPLE),two)
    maple_files=sorted(files(MAPLE))
    maple_id=pack(MAPLE,maple_files)
    with connect(root,['office.bundle','office.locate'],MAPLE) as api:
        denied=finish(api,start(api,'office.bundle',ids=[chosen[0].stem[-10:],maple_files[0].stem[-10:]]))
        assert not denied['ok'] and 'data' not in denied
        assert not finish(api,start(api,'office.locate',id=whale_id))['ok']
        assert len(invoke(api,'office.locate',id=maple_id)['items'])==2
    assert not any(item['name'].startswith('office.') for item in sender.rpc('tools/list')['tools'])
    print('PASS local mail copies to explicit ordered ZIP, separate actor, no cross-scope mixing or mailbox capability',flush=True)
    assert sender.tool('servant_next')['message'] is None
    assert all('SYNTH' not in str(p.control('history',**p.mail_ref(r))) for r in [row,other])
    assert sender.tool('servant_status',id=one)['state']=='taken'
    assert partner.tool('servant_status',id=two)['state']=='taken'
    assert dest.stem[-10:] in cmd('最近成果 表格') and dest.stem[-10:] not in cmd('最近成果 表格',MAPLE)
    print('PASS receipt separation, command text and formulas inert, selective export, actor, project, session, cancel and replay',flush=True)
    pending=review(one,'文档')
    with sqlite3.connect(dbpath) as db:
        db.execute("UPDATE grants SET digest='changed' WHERE id=?",(row['id'],))
    db.close()
    deny(pending)
    pending=review(one,'文档')
    cmd('项目消息 studio')
    assert '已确认' in cmd('确认项目 studio | '+str(no))
    assert '已确认' in cmd('确认项目 studio | '+str(one))
    deny(pending)
    pending=review(two,'文档',MAPLE)
    p.control('revoke',**p.mail_ref(other))
    p.approve(MAPLE,'studio','both')
    deny(pending,MAPLE)
    pending=review(mid,'文档',WHALE,'ui-test')
    with sqlite3.connect(dbpath) as db:
        db.execute('UPDATE grants SET expires=0 WHERE id=?',(gui['id'],))
    db.close()
    deny(pending)
    assert len(files())==4 and len(files(MAPLE))==2 and not list(output.rglob('*.tmp'))
    print('PASS changed grant, revoked and repaired mailbox, expiry, received elsewhere, existing files survive revocation',flush=True)
    if '--upgrade' in sys.argv:
        old=dist/'tools-0.18.0.zip'
        assert hashlib.sha256(old.read_bytes()).hexdigest()==OLD
        with ZipFile(old) as z:
            z.extractall(root/'previous')
        legacy=session(root/'previous/tools/dist/servant-tools.exe')
        grant=p.approve(WHALE,'old','in')
        cfg=p.profile(grant)
        cfg['command']=str(root/'previous/tools/dist/servant-tools.exe')
        previous=p.connect(cfg)
        old_id=previous.tool('servant_send',text=BODY)['queued']
        check_doc(commit(review(old_id,'文档',WHALE,'old')),old_id)
        assert previous.tool('servant_status',id=old_id)['state']=='taken'
        assert '已确认' in legacy.command(f'确认项目 old | #{old_id}')['notice']
        deny(f'来信文档 old | #{old_id}')
        print('PASS 0.18 MCP delivery, newer export, rollback receipt and no resurrection',flush=True)
    rev=p.approve(WHALE,'ui-test','in')
    rev_peer=p.connect(p.profile(rev))
    rid=rev_peer.tool('servant_send',text=BODY)['queued']
    before=files()
    with subprocess.Popen([fx,p.broker.with_name('ServantProjects.exe'),str(rev['id']),str(rev['expires']),
                           str(rid),'','revoke'],stdout=subprocess.PIPE,encoding='utf-8') as form:
        try:
            assert form.stdout.readline().strip()=='READY_FOR_REVOCATION'
            p.control('revoke',**p.mail_ref(rev))
            result,_=form.communicate(timeout=15)
            assert form.returncode==0 and result.startswith('PASS') and files()==before
            print(result.strip(),flush=True)
        finally:
            if form.poll() is None:
                form.kill()
    verify_schema(root,output,'mail')


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('Assertions required')
    with tempfile.TemporaryDirectory(prefix='servant-mailcopy-') as temporary:
        try:
            run(Path(temporary))
        finally:
            for peer in p.peers:
                peer.close()
