using System;
using System.IO;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Collections.Generic;
using System.Windows.Forms;
using System.Windows.Automation;
using System.Runtime.InteropServices;
using System.Text;
using System.Linq;
using System.Security.Cryptography;

internal static partial class App {
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int L,T,R,B; }
    delegate bool Each(IntPtr h, IntPtr arg);
    [DllImport("user32.dll")]static extern bool EnumWindows(Each cb, IntPtr arg);
    [DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")]static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out Rect rect);
    [DllImport("user32.dll")]static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr h,StringBuilder b,int len);
    [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
    static readonly string[] actions={"capture","record","inspect","invoke","fill"};
    static readonly string[] labels={"截图","录屏","查看控件","点击","填写"};
    static string Title(IntPtr h){
        var text=new StringBuilder(512);
        int n=GetWindowText(h,text,text.Capacity);
        return n>0&&n<511?text.ToString():"";
    }
    internal sealed class Ticket {
        public long Window,Start,Until;
        public int Pid;
        public string Name,Op,Args;
        public override string ToString(){return Name+"    ·    "+Pid;}
        public IntPtr Check(){
            IntPtr h=new IntPtr(Window);
            int pid;GetWindowThreadProcessId(h,out pid);
            if(!IsWindowVisible(h)||IsIconic(h)||pid!=Pid||Title(h)!=Name||Name.Length==0||DateTime.UtcNow.Ticks>Until)
                throw new InvalidOperationException("窗口已变化、最小化或授权已过期。");
            using(var p=Process.GetProcessById(pid))
                if(p.StartTime.ToUniversalTime().Ticks!=Start)throw new InvalidOperationException("进程已变化。");
            return h;
        }
    }
    static Ticket Target(IntPtr h){
        int pid;GetWindowThreadProcessId(h,out pid);
        using(var p=Process.GetProcessById(pid)){
            return new Ticket{Window=h.ToInt64(),Start=p.StartTime.ToUniversalTime().Ticks,Pid=pid,Name=Title(h)};
        }
    }
    static string Grants { get{return Path.Combine(Home,"once");} }
    internal static string Issue(IntPtr h,string op,string args){
        var target=Target(h);
        target.Until=DateTime.UtcNow.AddMinutes(2).Ticks;
        target.Check();
        target.Op=op;target.Args=args.Trim();
        Directory.CreateDirectory(Grants);
        foreach(string file in Directory.EnumerateFiles(Grants,"*.once").Take(300)){
            try{if(File.GetLastWriteTimeUtc(file)<DateTime.UtcNow.AddMinutes(-3))File.Delete(file);}catch(IOException){}
        }
        byte[] nonce=new byte[16];
        using(var rng=RandomNumberGenerator.Create())rng.GetBytes(nonce);
        string token=BitConverter.ToString(nonce).Replace("-","");
        var bytes=ProtectedData.Protect(Utf8.GetBytes(Json.Serialize(target)),null,DataProtectionScope.CurrentUser);
        using(var f=new FileStream(Path.Combine(Grants,token+".once"),FileMode.CreateNew,FileAccess.Write,FileShare.None))
            f.Write(bytes,0,bytes.Length);
        return token;
    }
    static string Perform(string op,string arg,string scope){
        if(!actions.Contains(op)||arg.Length!=32||!arg.All(Uri.IsHexDigit))throw new InvalidDataException("请从窗口助手复制本次授权指令。");
        string path=Path.Combine(Grants,arg+".once");
        if(!File.Exists(path))throw new InvalidDataException("授权不存在或已用过。");
        Ticket t;
        using(var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.None,4096,FileOptions.DeleteOnClose)){
            if(f.Length>65536)throw new InvalidDataException();
            byte[] data=new BinaryReader(f).ReadBytes((int)f.Length);
            t=Json.Deserialize<Ticket>(Utf8.GetString(ProtectedData.Unprotect(data,null,DataProtectionScope.CurrentUser)));
        }
        if(t.Op!=op)throw new InvalidOperationException("授权动作不符。");
        return Run(t,scope);
    }
    static string Run(Ticket t,string scope){
        var h=t.Check();
        if(t.Op=="capture"){
            using(var b=Capture(t)){
                string file=Save(scope,".png",s=>b.Save(s,ImageFormat.Png));
                return "已保存截图 "+file;
            }
        }
        if(t.Op=="record")return "已保存 5 秒无声录像 "+Save(scope,".avi",s=>Movie.Record(s,()=>Capture(t)));
        var root=AutomationElement.FromHandle(h);
        var controls=root.FindAll(TreeScope.Descendants,new OrCondition(
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Button),
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit)));
        if(controls.Count>250)throw new InvalidOperationException("控件太多，请选择更小的窗口。");
        var parts=t.Args.Split(new[]{'|','｜'},2);
        var names=new List<string>();
        var matches=new List<AutomationElement>();
        foreach(AutomationElement element in controls){
            var c=element.Current;
            if(c.ProcessId!=t.Pid||c.IsOffscreen||c.IsPassword||!c.IsEnabled)continue;
            string name=c.Name;
            if(String.IsNullOrWhiteSpace(name)||name.Length>80||name.Any(Char.IsControl))continue;
            bool button=c.ControlType==ControlType.Button;
            names.Add((button?"按钮 ":"输入框 ")+name);
            if(name==parts[0].Trim()&&button==(t.Op=="invoke"))matches.Add(element);
        }
        t.Check();
        if(t.Op=="inspect")return names.Count==0?"没有可用的具名控件。":String.Join("\n",names.Take(30));
        if(matches.Count!=1)throw new InvalidOperationException("需要唯一且可用的同名控件。");
        var el=matches[0];object pattern;
        if(t.Op=="invoke"&&el.TryGetCurrentPattern(InvokePattern.Pattern,out pattern)){
            t.Check();((InvokePattern)pattern).Invoke();return "已调用按钮 "+parts[0];
        }
        if(t.Op=="fill"&&parts.Length==2&&parts[1].Length<=2048&&el.TryGetCurrentPattern(ValuePattern.Pattern,out pattern)){
            var value=(ValuePattern)pattern;
            if(!el.Current.IsPassword&&!value.Current.IsReadOnly){
                t.Check();value.SetValue(parts[1].Trim());return "已填写 "+parts[0];
            }
        }
        throw new InvalidOperationException("控件不支持此操作。");
    }
    static Bitmap Capture(Ticket t){
        IntPtr h=t.Check();Rect r;
        if(!GetWindowRect(h,out r)||r.R<=r.L||r.B<=r.T||(long)(r.R-r.L)*(r.B-r.T)>9000000)throw new InvalidOperationException("窗口尺寸不支持");
        var b=new Bitmap(r.R-r.L,r.B-r.T,PixelFormat.Format24bppRgb);
        try{
            using(var g=Graphics.FromImage(b)){
                var dc=g.GetHdc();
                try{if(!PrintWindow(h,dc,2))throw new InvalidOperationException("目标窗口不支持捕获。");}
                finally{g.ReleaseHdc(dc);}
            }
            t.Check();return b;
        }catch{b.Dispose();throw;}
    }
    static Form Desktop(){
        var f=Panel("窗口助手",458);
        var windows=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,66,456,31,"");
        var refresh=ButtonAt(f,"刷新",494,61,100);
        refresh.Click+=(o,e)=>{
            windows.Items.Clear();
            EnumWindows((h,arg)=>{
                try{if(h!=f.Handle&&IsWindowVisible(h)&&!IsIconic(h)&&Title(h)!="")windows.Items.Add(Target(h));}catch{}
                return true;
            },IntPtr.Zero);
        };
        f.Shown+=(o,e)=>refresh.PerformClick();
        var ops=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,121,140,30,"");
        ops.Items.AddRange(labels);ops.SelectedIndex=0;
        var details=Place(f,new TextBox{Enabled=false},180,121,414,30,"");
        var help=Place(f,new Label(),24,166,570,48,"仅捕获所选窗口。录像固定 5 秒，不采集音频。");
        ops.SelectedIndexChanged+=(o,e)=>{
            details.Clear();details.Enabled=ops.SelectedIndex>=3;
            help.Text=new[]{"仅保存所选窗口，不捕获整个桌面。","录制所选窗口 5 秒，不采集音频。","读取按钮和输入框名称，不读取内容。","请输入唯一的按钮名。请检查点击的后果。","输入 控件名 | 内容，将替换该输入框已有文本。"}[ops.SelectedIndex];
        };
        var result=Place(f,new TextBox{ReadOnly=true,Multiline=true,ScrollBars=ScrollBars.Vertical},24,277,570,123,"");
        Place(f,new Label(),24,413,580,32,"授权指令仅可执行一次，2 分钟后失效。请只交给本地桌宠。");
        foreach(bool grant in new[]{false,true}){
            var b=ButtonAt(f,grant?"授权给桌宠":"直接执行",grant?192:24,218,152);
            b.Click+=(o,e)=>{
                try{
                    var t=windows.SelectedItem as Ticket;
                    if(t==null)throw new InvalidOperationException("请先选择目标窗口。");
                    t.Until=DateTime.UtcNow.AddMinutes(2).Ticks;
                    t.Op=actions[ops.SelectedIndex];t.Args=details.Text.Trim();
                    if(ops.SelectedIndex>=3&&t.Args.Length==0)throw new InvalidOperationException("请填写控件信息。");
                    if(ops.SelectedIndex>=3&&MessageBox.Show(f,"目标窗口 "+t.Name+"\n"+ops.Text+" "+t.Args,"确认本次动作",MessageBoxButtons.OKCancel)!=DialogResult.OK)return;
                    result.Text=grant?"/tools "+ops.Text+" "+Issue(t.Check(),t.Op,t.Args):Run(t,"desktop");
                    result.SelectAll();result.Focus();
                }catch(Exception ex){result.Text=ex.Message;}
            };
        }
        return f;
    }
}
