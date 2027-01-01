using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Windows.Forms;

internal static partial class App {
    // No launch operation is exported to --tool or the JSONL broker.
    static void RevealLocal(string path,bool select) {
        var args=(select?"/select,":"")+"\""+path+"\"";
        var win=Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        using(Process.Start(new ProcessStartInfo(Path.Combine(win,"explorer.exe"),args)
            {UseShellExecute=false,WorkingDirectory=win})){}
    }
    static void ResultsButton(Form parent,int x) {
        parent.Controls.OfType<Label>().First(l=>l.Text==parent.Text).Width=x-40;
        var entry=ButtonAt(parent,"最近成果",x,12,146);
        entry.BringToFront();
        entry.Click+=(o,e)=>{
            using(var dialog=OutputForm((path,copy)=>{
                if(copy)Clipboard.SetText(path);else RevealLocal(path,true);
            }))dialog.ShowDialog(parent);
        };
    }
    static Form OutputForm(Action<string,bool> act) {
        return NewOutputForm(act,(parent,summary)=>MessageBox.Show(parent,summary,"生成本地资料包",
            MessageBoxButtons.OKCancel,MessageBoxIcon.Information,MessageBoxDefaultButton.Button2)==DialogResult.OK);
    }
    static Form NewOutputForm(Action<string,bool> act,Func<Form,string,bool> confirm) {
        var f=Panel("最近成果",570);
        f.ClientSize=new Size(836,570);
        f.Controls[0].Width=425;
        f.StartPosition=FormStartPosition.CenterParent;
        var kind=Place(f,new ComboBox{AccessibleName="成果类型",DropDownStyle=ComboBoxStyle.DropDownList},475,18,172,30,"");
        foreach(var fmt in Formats)kind.Items.Add(Description(fmt));
        kind.SelectedIndex=0;
        var desktop=ButtonAt(f,"刷新桌面成果",662,12,150);
        kind.BringToFront();
        var note=Place(f,new Label(),24,72,785,32,"");
        var list=Place(f,new ListView{AccessibleName="成果记录",View=View.Details,FullRowSelect=true,
            HideSelection=false,MultiSelect=true,HeaderStyle=ColumnHeaderStyle.Nonclickable,BorderStyle=BorderStyle.None,
            BackColor=Color.White,ForeColor=f.ForeColor},24,106,788,235,"");
        list.Columns.Add("生成时间",236);
        list.Columns.Add("文件类型",156);
        list.Columns.Add("大小",140);
        list.Columns.Add("成果编号",216);
        var status=Place(f,new Label(),24,356,785,52,"");
        var locate=ButtonAt(f,"在文件夹中显示",24,409,174);
        var copy=ButtonAt(f,"复制完整路径",210,409,162);
        var check=ButtonAt(f,"核对文件",384,409,124);
        var bundle=ButtonAt(f,"打包所选",520,409,158);
        var close=ButtonAt(f,"关闭",690,409,122);
        close.Click+=(o,e)=>f.Close();
        f.CancelButton=close;
        Place(f,new Label(),24,469,780,30,"桌宠交接    先输入 /tools 交给桌面 成果编号，再填入一次性交接码。仅显示这一份成果。");
        var code=Place(f,new TextBox{AccessibleName="一次性交接码",MaxLength=128,UseSystemPasswordChar=true},24,506,565,33,"");
        var receive=ButtonAt(f,"接收桌宠成果",605,501,207);
        OutputPass pass=null;
        bool changing=false;
        foreach(var button in new[]{locate,copy,check,bundle}){
            var background=button.BackColor;
            button.EnabledChanged+=(o,e)=>button.BackColor=button.Enabled?background:Color.FromArgb(221,230,236);
        }
        Action sync=()=>{
            var selected=list.SelectedItems.Cast<ListViewItem>().Select(line=>(OutputEntry)line.Tag).ToArray();
            check.Enabled=copy.Enabled=locate.Enabled=selected.Length==1;
            bool view=selected.Length==1&&selected[0].Format=="zip";
            bundle.Text=view?"查看清单":"打包所选";
            bundle.Enabled=view||(pass==null&&selected.Length>=2&&selected.Length<=8&&
                selected.All(r=>r.Format!="zip")&&selected.Sum(r=>r.Size)<=BundleLimit);
            if(selected.Length>1)status.Text="已选 "+selected.Length+" 份 · "+SizeLabel(selected.Sum(r=>r.Size))+
                (bundle.Enabled?"    按列表顺序生成本地 ZIP，打包前请先确认内容。":"    请选择 2 至 8 份原件，合计不超过 64 MiB，不含资料包。");
            else if(selected.Length==0)status.Text="选一份核对或定位，按住 Ctrl 可选多份打包。";
        };
        Action refresh=()=>{
            list.Items.Clear();
            sync();
            var scope=pass==null?"desktop":pass.Scope;
            note.Text=pass==null?"本机独立应用    最近 64 份记录 · 按住 Ctrl 选择 2 至 8 份原件打包":"桌宠交接    有效至 "+new DateTime(pass.Expires,DateTimeKind.Utc).ToLocalTime().ToString("HH:mm:ss")+" · 刷新桌面成果或关闭窗口后退出";
            status.Text="先选一份记录。核对后可复制路径或在资源管理器中定位，不会自动打开文件。";
            try{
                var rows=pass==null?ListedOutputs(scope,Formats[kind.SelectedIndex])
                                   :new[]{FindOutput(scope,pass.Id)};
                foreach(var row in rows){
                    if(pass!=null)RequirePass(pass,row);
                    var line=new ListViewItem(new[]{row.LocalTime,Description(row.Format),SizeLabel(row.Size),row.Id});
                    line.Tag=row;
                    if(list.Items.Count%2==1)line.BackColor=Color.FromArgb(239,246,249);
                    list.Items.Add(line);
                }
                if(rows.Length==0)status.Text="暂无记录。这里仅列出新版工具生成的成果。";
                if(pass!=null)list.Items[0].Selected=true;
            }catch(Exception ex){status.Text=ex.Message;}
            if(list.Items.Count>0)sync();
        };
        Action back=()=>{
            changing=true;
            pass=null;code.Clear();kind.Visible=kind.Enabled=true;kind.SelectedIndex=0;
            changing=false;
            refresh();
        };
        list.SelectedIndexChanged+=(o,e)=>{
            sync();
            if(list.SelectedItems.Count==1)status.Text="每次操作均会重新核对文件大小与 SHA-256，文件已修改时将停止。";
        };
        kind.SelectedIndexChanged+=(o,e)=>{if(!changing&&pass==null)refresh();};
        desktop.Click+=(o,e)=>back();
        receive.Click+=(o,e)=>{
            string token=code.Text.Trim();
            code.Clear();
            try{
                pass=TakeOutput(token);
                kind.Visible=kind.Enabled=false;
                kind.SelectedIndex=0;
                refresh();
                if(list.Items.Count!=1)throw new InvalidDataException();
                status.Text="已核对这份桌宠成果。显示文件夹时，也会看见同目录的其他文件名。";
            }catch(Exception){
                back();
                status.Text="交接码无效、已过期、已使用或文件已变更。请重新核对。";
            }
        };
        Action<int> inspect=mode=>{
            if(list.SelectedItems.Count!=1)return;
            var item=(OutputEntry)list.SelectedItems[0].Tag;
            var scope=pass==null?"desktop":pass.Scope;
            try{
                var entry=FindOutput(scope,item.Id);
                if(entry.Name!=item.Name||entry.Digest!=item.Digest)throw new InvalidDataException("记录已更新，请刷新。");
                if(pass!=null)RequirePass(pass,entry);
                var path=VerifyOutput(scope,entry);
                if(pass!=null)RequirePass(pass,FindOutput(scope,item.Id));
                if(mode!=0)act(path,mode==1);
                status.Text=(mode==0?"已核对文件":mode==1?"已复制完整路径":"已请求资源管理器定位")+"    "+entry.Name+"\nSHA-256    "+entry.Digest;
            }catch(Exception ex){status.Text="未完成操作。"+ex.Message;}
        };
        bundle.Click+=(o,e)=>{
            if(!bundle.Enabled)return;
            if(list.SelectedItems.Count==1){
                try{ShowBundle(f,pass,(OutputEntry)list.SelectedItems[0].Tag);}
                catch(Exception ex){status.Text="无法查看清单。"+ex.Message;}
                return;
            }
            if(pass!=null)return;
            var rows=list.SelectedItems.Cast<ListViewItem>().OrderBy(line=>line.Index)
                .Select(line=>(OutputEntry)line.Tag).ToArray();
            var summary="将完整复制以下文件，含原图、元数据和录屏内容。\n\n"+
                String.Join("\n",rows.Select(row=>row.Id+"    "+Description(row.Format)+"    "+SizeLabel(row.Size)))+
                "\n\nZIP 未加密。只在本机保存，不会自动发送。\n请核对敏感内容。确认生成？";
            if(!confirm(f,summary))return;
            try{
                f.UseWaitCursor=true;
                string message=SaveBundle("desktop",rows);
                changing=true;
                kind.SelectedIndex=Array.IndexOf(Formats,"zip");
                changing=false;
                refresh();
                if(HistoryWarning!=""){
                    MessageBox.Show(f,HistoryWarning+message,"请保存路径");
                }else{
                    status.Text=message.Split('\n')[0]+"\n可选中资料包核对或定位文件。";
                }
            }catch(Exception ex){status.Text="未能打包。"+ex.Message;}
            finally{f.UseWaitCursor=false;changing=false;}
        };
        check.Click+=(o,e)=>inspect(0);
        copy.Click+=(o,e)=>inspect(1);
        locate.Click+=(o,e)=>inspect(2);
        f.Shown+=(o,e)=>refresh();
        return f;
    }
    static void ShowBundle(Form owner,OutputPass pass,OutputEntry row){
        var scope=pass==null?"desktop":pass.Scope;
        var live=FindOutput(scope,row.Id);
        if(live.Name!=row.Name||live.Digest!=row.Digest)throw new InvalidDataException("记录已更新，请刷新。");
        if(pass!=null)RequirePass(pass,live);
        string path;
        var items=BundleDirectory(scope,live,out path);
        using(var f=Panel("资料包清单",468)){
            f.StartPosition=FormStartPosition.CenterParent;
            Place(f,new Label(),24,71,572,30,row.Id+"    ·    "+items.Length+" 份副本    ·    "+SizeLabel(row.Size));
            var list=Place(f,new ListView{View=View.Details,FullRowSelect=true,
                AccessibleName="资料包成员",HeaderStyle=ColumnHeaderStyle.Nonclickable,BorderStyle=BorderStyle.None,
                BackColor=Color.White,ForeColor=f.ForeColor},24,107,572,213,"");
            list.Columns.Add("序号",70);
            list.Columns.Add("原件编号",172);
            list.Columns.Add("文件类型",168);
            list.Columns.Add("原件大小",134);
            foreach(var item in items){
                var line=new ListViewItem(new[]{(list.Items.Count+1).ToString("D2"),item.id,Description(item.format),SizeLabel(item.bytes)});
                if(list.Items.Count%2==1)line.BackColor=Color.FromArgb(239,246,249);
                list.Items.Add(line);
            }
            Place(f,new Label(),24,337,572,60,
                "已核对资料包摘要。只读包内目录，不解压、不打开原件。\nZIP 未加密，可能包含原图、元数据和录屏内容。");
            var close=ButtonAt(f,"返回",454,406,142);
            close.Click+=(o,e)=>f.Close();
            f.CancelButton=close;
            if(pass!=null)RequirePass(pass,FindOutput(scope,row.Id));
            f.ShowDialog(owner);
        }
    }
}
