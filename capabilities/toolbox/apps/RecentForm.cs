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
            HideSelection=false,MultiSelect=false,HeaderStyle=ColumnHeaderStyle.Nonclickable,BorderStyle=BorderStyle.None,
            BackColor=Color.White,ForeColor=f.ForeColor},24,106,788,235,"");
        list.Columns.Add("生成时间",236);
        list.Columns.Add("文件类型",156);
        list.Columns.Add("大小",140);
        list.Columns.Add("成果编号",216);
        var status=Place(f,new Label(),24,356,785,52,"");
        var locate=ButtonAt(f,"在文件夹中显示",24,409,198);
        var copy=ButtonAt(f,"复制完整路径",236,409,170);
        var check=ButtonAt(f,"核对文件",420,409,145);
        var close=ButtonAt(f,"关闭",680,409,132);
        close.Click+=(o,e)=>f.Close();
        f.CancelButton=close;
        Place(f,new Label(),24,469,780,30,"桌宠交接    先输入 /tools 交给桌面 成果编号，再填入一次性交接码。仅显示这一份成果。");
        var code=Place(f,new TextBox{AccessibleName="一次性交接码",MaxLength=128,UseSystemPasswordChar=true},24,506,565,33,"");
        var receive=ButtonAt(f,"接收桌宠成果",605,501,207);
        OutputPass pass=null;
        bool changing=false;
        Action sync=()=>{
            check.Enabled=copy.Enabled=locate.Enabled=list.SelectedItems.Count==1;
        };
        Action refresh=()=>{
            list.Items.Clear();
            sync();
            var scope=pass==null?"desktop":pass.Scope;
            note.Text=pass==null?"本机独立应用    最近 64 份记录 · 不读取目录中的其他文件":"桌宠交接    有效至 "+new DateTime(pass.Expires,DateTimeKind.Utc).ToLocalTime().ToString("HH:mm:ss")+" · 刷新桌面成果或关闭窗口后退出";
            status.Text="先选一份记录。核对后可复制路径或在资源管理器中定位，不会自动打开文件。";
            try{
                var rows=pass==null?History(scope).Where(r=>kind.SelectedIndex==0||r.Format==Formats[kind.SelectedIndex]).ToArray()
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
            sync();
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
        check.Click+=(o,e)=>inspect(0);
        copy.Click+=(o,e)=>inspect(1);
        locate.Click+=(o,e)=>inspect(2);
        f.Shown+=(o,e)=>refresh();
        return f;
    }
}
