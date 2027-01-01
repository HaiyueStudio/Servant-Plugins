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
using System.Threading;
using System.Threading.Tasks;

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
    [DllImport("user32.dll",SetLastError=true)]static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr wParam,IntPtr lParam,uint flags,uint timeout,out IntPtr result);
    [DllImport("user32.dll")]static extern bool SetProcessDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]static extern bool SetProcessDPIAware();
    static void DpiAware(){
        try{SetProcessDpiAwarenessContext(new IntPtr(-4));}
        catch(EntryPointNotFoundException){SetProcessDPIAware();}
    }
    static readonly string[] actions={"capture","record","inspect","invoke","fill","form","check","select","plan"};
    static readonly string[] labels={"截图","录屏","查看控件","点击","填写","填表","设置勾选","下拉选择","组合填表"};
    static string Title(IntPtr h){
        var text=new StringBuilder(512);
        int n=GetWindowText(h,text,text.Capacity);
        return n>0&&n<511?text.ToString():"";
    }
    internal sealed class Ticket {
        public long Window,Start,Until;
        public int Pid;
        public int[] Area,Layout,Masks;
        internal Ticket Copy(){
            var copy=(Ticket)MemberwiseClone();
            copy.Area=Area==null?null:(int[])Area.Clone();
            copy.Layout=Layout==null?null:(int[])Layout.Clone();
            copy.Masks=Masks==null?null:(int[])Masks.Clone();
            return copy;
        }
        internal void ClearRegion(){Area=Layout=Masks=null;}
        public string Name,Op,Args,ChoiceSeal;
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
    internal static Ticket Target(IntPtr h){
        int pid;GetWindowThreadProcessId(h,out pid);
        using(var p=Process.GetProcessById(pid)){
            return new Ticket{Window=h.ToInt64(),Start=p.StartTime.ToUniversalTime().Ticks,Pid=pid,Name=Title(h)};
        }
    }
    internal static string Issue(IntPtr h,string op,string args){
        return Issue(Target(h),op,args);
    }
    internal static string Issue(Ticket target,string op,string args,string scope=""){
        target=target.Copy();
        if(op!="record"&&op!="capture")target.ClearRegion();
        target.Until=DateTime.UtcNow.AddMinutes(2).Ticks;
        var h=target.Check();
        if(target.Masks!=null){
            if(target.Layout==null)throw new InvalidDataException("遮挡需要重新预览窗口。");
            VerifyLayout(target,h);
            MasksFor(target,new Size(target.Layout[0],target.Layout[1]));
        }
        if(op=="plan"&&String.IsNullOrWhiteSpace(scope))throw new InvalidDataException("组合填表必须限定范围。");
        if((IsChoice(op)||op=="plan")&&String.IsNullOrEmpty(target.ChoiceSeal))throw new InvalidOperationException("请先核对控件状态。");
        target.Op=ExpectedOp(target,op);target.Args=args.Trim();
        return IssueScoped(target,scope);
    }
    static string Perform(string op,string arg,string scope){
        DpiAware();
        if(op=="frame")return ReceiveFrame(arg,scope);
        if((!actions.Contains(op)&&!PickerOp(op)&&op!="review-check"&&op!="review-select"&&op!="review-plan")||arg.Length!=32||!arg.All(Uri.IsHexDigit))throw new InvalidDataException("请从窗口助手复制本次授权指令。");
        Ticket t=RedeemOnce<Ticket>(arg,scope);
        if(t.Op!=ExpectedOp(t,op))throw new InvalidOperationException("授权动作不符。");
        t.Op=op;
        if(t.Op=="record"){
            using(var stop=EventWaitHandle.OpenExisting(EventName(arg)))
                return Run(t,scope,stop);
        }
        return Run(t,scope,null);
    }
    internal static string EventName(string token){return @"Local\ServantRecord_"+ScopeKey(token.ToUpperInvariant());}
    static void EnsureResponsive(IntPtr h){
        IntPtr unused;
        if(SendMessageTimeout(h,0,IntPtr.Zero,IntPtr.Zero,2|32,450,out unused)==IntPtr.Zero)
            throw new InvalidOperationException("目标窗口未响应或不可访问，请稍后重试。");
    }
    static string Run(Ticket t,string scope,WaitHandle stop){
        var h=t.Check();
        EnsureResponsive(h);
        if(t.Op=="capture"){
            using(var b=Capture(t)){
                string file=Save(scope,".png",s=>b.Save(s,ImageFormat.Png));
                OutputInfo(t,file,b.Size,1,0,false);
                return "已保存截图"+MaskNote(t)+" "+file;
            }
        }
        if(t.Op=="record"){
            var settings=String.IsNullOrEmpty(t.Args)?new[]{"5","8"}:t.Args.Split(',');
            if(settings.Length!=2)throw new InvalidDataException("无效的录像设置。");
            int seconds=Int32.Parse(settings[0]),fps=Int32.Parse(settings[1]),frames=0;
            // A killed plug-in or desktop app must not leave a recorder capturing unseen.
            int owner;
            if(!Int32.TryParse(Environment.GetEnvironmentVariable("SERVANT_RECORDER_PID"),out owner))
                throw new InvalidOperationException("找不到录屏发起进程。");
            string file;
            Size pixels=Size.Empty;
            using(var launcher=Process.GetProcessById(owner))
            using(var self=Process.GetCurrentProcess()){
                if(launcher.Handle==IntPtr.Zero||launcher.StartTime>self.StartTime)
                    throw new InvalidOperationException("录屏发起进程已变更。");
                Action live=()=>{
                    if(launcher.HasExited)throw new OperationCanceledException("发起进程已退出。");
                };
                file=Save(scope,".avi",s=>{
                    frames=Movie.Record(s,()=>{
                        live();
                        var image=Capture(t);
                        pixels=image.Size;
                        return image;
                    },seconds,fps,stop);
                    live();
                });
            }
            OutputInfo(t,file,pixels,frames,fps,frames!=seconds*fps);
            return String.Format("{0}已保存 {1:0.##} 秒无声录像 · {2} 帧 · {3} fps{4}  {5}",
                frames==seconds*fps?"":"提前停止，",frames/(double)fps,frames,fps,MaskNote(t),file);
        }
        if(PickerOp(t.Op))return DiscoverChoices(t);
        if(t.Op=="review-plan")return ReviewPlan(t);
        if(t.Op=="plan")return WithWindowLock(t,()=>ExecutePlan(t));
        if(IsChoice(t.Op)||t.Op.StartsWith("review-"))return ExecuteChoice(t);
        if(t.Op=="inspect")return AccessControls(t);
        return WithWindowLock(t,()=>AccessControls(t));
    }
    static string AccessControls(Ticket t){
        var h=t.Check();
        var root=AutomationElement.FromHandle(h);
        var controls=root.FindAll(TreeScope.Descendants,new OrCondition(
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Button),
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.CheckBox),
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.ComboBox),
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit)));
        if(controls.Count>250)throw new InvalidOperationException("控件太多，请选择更小的窗口。");
        if(t.Op=="fill"||t.Op=="form")return ApplyFields(t,root,controls);
        var parts=t.Args.Split(new[]{'|','｜'},2);
        var names=new List<string>();
        var matches=new List<AutomationElement>();
        foreach(AutomationElement element in controls){
            var c=element.Current;
            if(c.ProcessId!=t.Pid||c.IsOffscreen||c.IsPassword||!c.IsEnabled)continue;
            string name=c.Name;
            if(String.IsNullOrWhiteSpace(name)||name.Length>80||name.Any(Char.IsControl))continue;
            bool button=c.ControlType==ControlType.Button;
            names.Add((button?"按钮 ":c.ControlType==ControlType.CheckBox?"复选框 ":c.ControlType==ControlType.ComboBox?"下拉框 ":"输入框 ")+name);
            if(name==parts[0].Trim()&&button==(t.Op=="invoke"))matches.Add(element);
        }
        t.Check();
        if(t.Op=="inspect")return names.Count==0?"没有可用的具名控件。":String.Join("\n",names.Take(30));
        if(matches.Count!=1)throw new InvalidOperationException("需要唯一且可用的同名控件。");
        var el=matches[0];object pattern;
        if(t.Op=="invoke"&&el.TryGetCurrentPattern(InvokePattern.Pattern,out pattern)){
            t.Check();
            try{((InvokePattern)pattern).Invoke();}
            catch(Exception){throw new UnverifiedAction();}
            return "已调用按钮 "+parts[0];
        }
        throw new InvalidOperationException("控件不支持此操作。");
    }
    static Bitmap Capture(Ticket t){
        IntPtr h=t.Check();EnsureResponsive(h);Rect r;
        if(!GetWindowRect(h,out r)||r.R<=r.L||r.B<=r.T||(long)(r.R-r.L)*(r.B-r.T)>9000000)throw new InvalidOperationException("窗口尺寸不支持");
        var size=new Size(r.R-r.L,r.B-r.T);
        var area=BoundsFor(t.Area,size);
        var masks=MasksFor(t,size);
        VerifyLayout(t,h);
        var b=new Bitmap(size.Width,size.Height,PixelFormat.Format24bppRgb);
        try{
            using(var g=Graphics.FromImage(b)){
                var dc=g.GetHdc();
                try{if(!PrintWindow(h,dc,2))throw new InvalidOperationException("目标窗口不支持捕获。");}
                finally{g.ReleaseHdc(dc);}
            }
            t.Check();
            if(IsUniform(b))throw new InvalidDataException("窗口返回单色或空白画面，未保存。请检查窗口渲染或内容保护。");
            Rect after;
            if(!GetWindowRect(h,out after)||after.R-after.L!=size.Width||after.B-after.T!=size.Height)
                throw new InvalidDataException("捕获时窗口尺寸变化，请重试。");
            VerifyLayout(t,h);
            Redact(b,masks);
            if(t.Area==null)return b;
            Bitmap crop=b.Clone(area,b.PixelFormat);
            b.Dispose();return crop;
        }catch{b.Dispose();throw;}
    }
    internal static bool IsUniform(Bitmap b){
        int sample=b.GetPixel(0,0).ToArgb();
        for(int y=0;y<b.Height;y+=Math.Max(1,b.Height/32))
            for(int x=0;x<b.Width;x+=Math.Max(1,b.Width/48))
                if(b.GetPixel(x,y).ToArgb()!=sample)return false;
        return true;
    }
    // Use the same one-shot child for GUI and extension. Killing a stuck provider cannot hang the form.
    internal static string Worker(string op,string token,string scope){
        var info=new ProcessStartInfo(Application.ExecutablePath,"--tool"){
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,
            RedirectStandardOutput=true,StandardOutputEncoding=Utf8};
        using(var owner=Process.GetCurrentProcess())info.EnvironmentVariables["SERVANT_RECORDER_PID"]=owner.Id.ToString();
        using(var p=Process.Start(info)){
            try{
                byte[] bytes=Utf8.GetBytes(Json.Serialize(new{v=1,op=op,arg=token,scope=scope}));
                var read=p.StandardOutput.ReadToEndAsync();
                p.StandardInput.BaseStream.Write(bytes,0,bytes.Length);
                p.StandardInput.Close();
                if(!p.WaitForExit(op=="record"?35000:op=="plan"?15000:6000)){
                    p.Kill();
                    if(IsChoice(op)||op=="plan"||op=="fill"||op=="form"||op=="invoke")throw new UnverifiedAction();
                    throw new TimeoutException("目标应用响应超时，已终止本次工具。");
                }
                if(!read.Wait(1500))throw new TimeoutException("工具结果未送达。");
                var response=Json.Deserialize<Dictionary<string,object>>(read.Result);
                if(!Object.Equals(response["ok"],true))throw new InvalidOperationException((string)response["message"]);
                return (string)response["message"];
            }finally{
                if(!p.HasExited)p.Kill();
                string ticket=Path.Combine(Grants,token+".once");
                if(File.Exists(ticket))File.Delete(ticket);
            }
        }
    }
    static IEnumerable<Ticket> ListTargets(IntPtr owner){
        var choices=new List<Ticket>();
        EnumWindows((h,arg)=>{
            try{if(h!=owner&&IsWindowVisible(h)&&!IsIconic(h)&&Title(h)!="")choices.Add(Target(h));}catch{}
            return true;
        },IntPtr.Zero);
        return choices;
    }
    static Form Desktop(){return WindowForm(ListTargets);}
    internal static Form WindowForm(Func<IntPtr,IEnumerable<Ticket>> choices){
        return WindowForm(choices,(owner,message)=>MessageBox.Show(owner,message,"确认本次动作",MessageBoxButtons.OKCancel,
            MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.OK);
    }
    internal static Form WindowForm(Func<IntPtr,IEnumerable<Ticket>> choices,Func<Form,string,bool> confirm){
        var f=Panel("窗口助手",617);
        ResultsButton(f,448);
        f.Controls.OfType<Label>().First(l=>l.Text==f.Text).Width=245;
        var frames=ButtonAt(f,"录屏选帧",290,12,146);
        frames.Click+=(o,e)=>{
            using(var picker=FrameForm(confirm))picker.ShowDialog(f);
        };
        var binding=ScopeField(f,532);
        var scopeHelp=f.Controls.OfType<Label>().Single(item=>item.AccessibleName=="范围说明");
        string optionalScope=scopeHelp.Text;
        var windows=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,66,456,31,"");
        var refresh=ButtonAt(f,"刷新",494,61,100);
        refresh.Click+=(o,e)=>{
            // Refresh must not silently remove coverage for an unchanged source.
            var previous=windows.Items.Cast<Ticket>().ToList();
            windows.Items.Clear();
            foreach(var target in choices(f.Handle)){
                var old=previous.FirstOrDefault(p=>p.Window==target.Window&&p.Start==target.Start&&
                    p.Pid==target.Pid&&p.Name==target.Name);
                windows.Items.Add(old??target);
            }
        };
        f.Shown+=(o,e)=>refresh.PerformClick();
        var ops=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,121,140,30,"");
        ops.Items.AddRange(labels);ops.SelectedIndex=0;
        var details=Place(f,new TextBox{Enabled=false,MaxLength=2100},180,121,414,30,"");
        var duration=Place(f,new NumericUpDown{Minimum=1,Maximum=30,Value=5,Visible=false},180,121,80,30,"5");
        var durationLabel=Place(f,new Label{Visible=false},266,124,100,28,"秒");
        var fps=Place(f,new NumericUpDown{Minimum=4,Maximum=15,Value=8,Visible=false},333,121,80,30,"8");
        var fpsLabel=Place(f,new Label{Visible=false},419,124,145,28,"帧 / 秒");
        var help=Place(f,new Label(),24,166,570,48,"仅保存所选窗口，不捕获整个桌面。");
        ops.SelectedIndexChanged+=(o,e)=>{
            details.Clear();details.Enabled=ops.SelectedIndex>=3;
            bool recording=ops.SelectedIndex==1;
            details.Visible=!recording;
            duration.Visible=durationLabel.Visible=fps.Visible=fpsLabel.Visible=recording;
            help.Text=new[]{"仅保存所选窗口，不捕获整个桌面。","时长 1–30 秒，每秒 4–15 帧。录制时可停止，保留已录画面。","读取可用的按钮、输入框、复选框和下拉框名称，不读取内容。","请输入唯一的按钮名。请检查点击的后果。","输入 控件名 | 内容，将替换该输入框已有文本。","输入 姓名 | 小鲸；城市 | 杭州。最多 6 项，逐项核对，不提交。",
                "输入 复选框名 | 选中 或 复选框名 | 取消。先核对当前状态，不重复切换。",
                "输入 下拉框名 | 选项名。核对选项和现态，仅支持收起的不可输入单选框。",
                "填写|姓名|小鲸；勾选|提醒|选中；选择|频率|每周。确认前会在本机读取所列控件现态，勿填写敏感信息。"}[ops.SelectedIndex];
        };
        var result=Place(f,new TextBox{ReadOnly=true,Multiline=true,ScrollBars=ScrollBars.Vertical},24,377,570,113,"");
        Place(f,new Label(),24,498,575,33,"指令仅可使用一次，2 分钟后失效。录制时可输入 /tools 停止录屏。");
        var run=ButtonAt(f,"直接执行",24,272,152);
        var authorize=ButtonAt(f,"授权给桌宠",192,272,152);
        var status=Place(f,new Label(),24,328,570,38,"尚未运行");
        var stop=ButtonAt(f,"停止并保存",362,272,150);
        var revoke=ButtonAt(f,"撤销授权",362,272,150);
        string lastCode=null;
        stop.Visible=false;
        revoke.BringToFront();
        revoke.Enabled=false;
        revoke.Click+=(o,e)=>{
            status.Text=Revoke(lastCode)?"本次授权已撤销。":"授权已使用、已失效或正在执行。";
            lastCode=null;result.Clear();revoke.Enabled=false;
        };
        var crop=ButtonAt(f,"选区与遮挡",24,211,122);
        var reset=ButtonAt(f,"重置范围",155,211,122);
        var choose=ButtonAt(f,"选取控件",24,211,135);
        var editPlan=ButtonAt(f,"编辑步骤",24,211,135);
        var hint=Place(f,new Label(),174,218,420,45,"可从所选窗口读取名称。选取后仍需确认操作。");
        var selection=Place(f,new Label(),291,218,305,42,"");
        var clock=new Stopwatch();
        var timer=new System.Windows.Forms.Timer{Interval=200};
        timer.Tick+=(o,e)=>status.Text=String.Format("正在{0}   {1:0.0} 秒",ops.Text,clock.Elapsed.TotalSeconds);
        EventWaitHandle signal=null;
        stop.Enabled=false;
        stop.Click+=(o,e)=>{if(signal!=null){signal.Set();stop.Enabled=false;status.Text="正在结束录制…";}};
        bool running=false,close=false;
        Action syncArea=()=>{
            var chosen=windows.SelectedItem as Ticket;
            bool enabled=chosen!=null&&ops.SelectedIndex<=1;
            bool picking=ops.SelectedIndex>=0&&IsChoice(actions[ops.SelectedIndex]);
            bool planning=ops.SelectedIndex>=0&&actions[ops.SelectedIndex]=="plan";
            scopeHelp.Text=planning?"组合填表授权必须粘贴 /tools 当前范围 的结果。直接执行无需填写。":optionalScope;
            choose.Visible=picking;
            editPlan.Visible=planning;
            frames.Enabled=!running;
            editPlan.Enabled=planning&&chosen!=null&&!running;
            hint.Visible=picking||planning;
            hint.Text=planning?"可组合 1–6 项。授权给桌宠时，请先填写下方的档案范围。":"可从所选窗口读取名称。选取后仍需确认操作。";
            choose.Enabled=picking&&!running&&chosen!=null;
            crop.Visible=reset.Visible=selection.Visible=!picking&&!planning;
            crop.Enabled=enabled&&!running;
            reset.Enabled=enabled&&!running&&chosen.Area!=null;
            selection.Text=!enabled?"":chosen.Area==null?"捕获范围    整个窗口":
                String.Format("{0} × {1} 像素{2}",chosen.Area[4],chosen.Area[5],MaskNote(chosen));
        };
        choose.Click+=(o,e)=>{
            var t=windows.SelectedItem as Ticket;
            if(t==null||running||!IsChoice(actions[ops.SelectedIndex]))return;
            using(var picker=ChoicePicker(t.Copy(),actions[ops.SelectedIndex])){
                if(picker.ShowDialog(f)==DialogResult.OK){
                    details.Text=(string)picker.Tag;
                    status.Text="已带回目标值，尚未操作或授权。";
                }
            }
        };
        editPlan.Click+=(o,e)=>{
            var t=windows.SelectedItem as Ticket;
            if(t==null||running||actions[ops.SelectedIndex]!="plan")return;
            try{
                using(var editor=PlanEditor(t.Copy(),details.Text)){
                    if(editor.ShowDialog(f)==DialogResult.OK){
                        details.Text=(string)editor.Tag;
                        status.Text="步骤已带回。核对确认后才会执行或授权。";
                    }
                }
            }catch(Exception ex){status.Text=ex.Message;}
        };
        windows.SelectedIndexChanged+=(o,e)=>{
            if(ops.SelectedIndex>=0&&(IsChoice(actions[ops.SelectedIndex])||actions[ops.SelectedIndex]=="plan"))details.Clear();
            syncArea();
        };
        ops.SelectedIndexChanged+=(o,e)=>syncArea();
        syncArea();
        Action discardPrevious=()=>{
            if(lastCode==null)return;
            if(Revoke(lastCode))status.Text+=" 已撤销上一次未使用的授权。";
            lastCode=null;result.Clear();revoke.Enabled=false;
        };
        reset.Click+=(o,e)=>{
            var chosen=(Ticket)windows.SelectedItem;
            if(chosen.Masks!=null&&MessageBox.Show(f,"清除所有遮挡和裁剪，恢复整个窗口？","重置范围",
                MessageBoxButtons.OKCancel,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.OK)return;
            chosen.ClearRegion();syncArea();status.Text="已恢复整个窗口。";discardPrevious();
        };
        crop.Click+=async(o,e)=>{
            var chosen=windows.SelectedItem as Ticket;
            if(chosen==null||running)return;
            running=true;syncArea();
            foreach(var c in new Control[]{windows,ops,run,authorize,revoke,refresh})c.Enabled=false;
            status.Text="正在获取所选窗口的预览…";
            try{
                var editing=chosen.Copy();
                using(var image=await GetPreview(editing)){
                    if(!close&&PickRegion(f,image,editing)){
                        chosen.Area=editing.Area;chosen.Layout=editing.Layout;chosen.Masks=editing.Masks;
                        status.Text="已更新范围"+MaskNote(chosen)+"。";
                        discardPrevious();
                    }else status.Text="已保留原有范围。";
                }
            }catch(Exception ex){status.Text=ex.Message;}
            finally{
                running=false;syncArea();
                foreach(var c in new Control[]{windows,ops,run,authorize,refresh})c.Enabled=true;
                revoke.Enabled=lastCode!=null;
                if(close)f.Close();
            }
        };
        f.FormClosing+=(o,e)=>{
            if(running){e.Cancel=true;close=true;if(signal!=null)signal.Set();}
        };
        f.FormClosed+=(o,e)=>timer.Dispose();
        foreach(var b in new[]{run,authorize}){
            b.Click+=async(o,e)=>{
                if(running)return;
                try{
                    var t=windows.SelectedItem as Ticket;
                    if(t==null)throw new InvalidOperationException("请先选择目标窗口。");
                    string op=actions[ops.SelectedIndex];
                    string args=op=="record"?duration.Value+","+fps.Value:details.Text.Trim();
                    if(ops.SelectedIndex>=3&&args.Length==0)throw new InvalidOperationException("请填写控件信息。");
                    if(op=="fill"||op=="form"){
                        var changes=ParseFields(args,op=="form");
                        if(changes.Count>1&&args.Length>600)throw new InvalidDataException("多项填写请将总长度限制在 600 字以内，以便核对。");
                    }
                    string scope=b==authorize?binding.Text:"";
                    if(ops.SelectedIndex>=3&&t.Name.Any(c=>Char.IsControl(c)||Char.GetUnicodeCategory(c)==System.Globalization.UnicodeCategory.Format))
                        throw new InvalidOperationException("窗口标题含控制字符，无法核对。");
                    string prompt="目标窗口 "+t.Name+"   ·   "+t.Pid+"\n"+ops.Text+" "+args;
                    if(op=="plan"&&b==authorize&&(String.IsNullOrWhiteSpace(scope)||scope=="desktop"||
                       scope.Trim()!=scope||Utf8.GetByteCount(scope)>512||scope.Any(c=>Char.IsControl(c)||
                       Char.GetUnicodeCategory(c)==System.Globalization.UnicodeCategory.Format||c=='\u2028'||c=='\u2029')))
                        throw new InvalidOperationException("组合填表需要限定档案。请先粘贴 /tools 当前范围 的完整结果。");
                    if(IsChoice(op)||op=="plan"){
                        running=true;syncArea();
                        t=t.Copy();
                        foreach(var c in new Control[]{run,authorize,revoke,ops,refresh,windows,duration,fps,details,binding})c.Enabled=false;
                        status.Text="正在核对控件、选项与当前状态…";
                        if(op=="plan"){
                            string summary=await Task.Run(()=>PreparePlan(t,args));
                            prompt="目标窗口 "+t.Name+"   ·   "+t.Pid+"\n组合填表，按顺序处理\n"+summary+
                                "\n程序可能自动保存。异常即停止，不撤销已做的更改，不点提交。";
                        }else{
                            t.ChoiceSeal=await Task.Run(()=>PrepareChoice(t,op,args));
                            prompt+=t.ChoiceSeal.StartsWith("same.")?"\n已符合要求。只核对，不更改。":
                                "\n将变更一次并回读。目标程序可能自动保存或联动其他控件。";
                        }
                        if(close)return;
                        prompt+=b==authorize?"\n授权范围 "+(scope.Length==0?"任意持码档案":scope):"\n由窗口助手直接执行。";
                    }
                    if(ops.SelectedIndex>=3&&!confirm(f,prompt)){status.Text="已取消本次动作。";return;}
                    string code=Issue(t,op,args,op=="plan"&&b==run?"desktop":scope);
                    if(b==authorize){
                        Revoke(lastCode);
                        lastCode=code;
                        revoke.Enabled=true;
                        result.Text="/tools "+ops.Text+" "+code;
                        status.Text=binding.Text.Length>0?"已限定桌宠范围，请复制指令给对应档案。":"未限定档案，请仅复制给可信桌宠。";
                    }else{
                        running=true;syncArea();
                        foreach(var c in new Control[]{run,authorize,ops,refresh,windows,duration,fps,details})c.Enabled=false;
                        if(op=="record"){
                            signal=new EventWaitHandle(false,EventResetMode.ManualReset,EventName(code));
                            revoke.Visible=false;stop.Visible=true;stop.Enabled=true;
                        }
                        result.Text="";clock.Restart();timer.Start();
                        result.Text=await Task.Run(()=>Worker(op,code,"desktop"));
                        status.Text="本次操作已结束";
                    }
                    result.SelectAll();result.Focus();
                }catch(Exception ex){status.Text="未完成";result.Text=ex.Message;}
                finally{
                    running=false;syncArea();timer.Stop();clock.Stop();
                    if(signal!=null){signal.Dispose();signal=null;}
                    stop.Enabled=false;stop.Visible=false;revoke.Visible=true;
                    foreach(var c in new Control[]{run,authorize,ops,refresh,windows,duration,fps})c.Enabled=true;
                    details.Enabled=ops.SelectedIndex>=3;binding.Enabled=true;revoke.Enabled=lastCode!=null;
                    if(close)f.Close();
                }
            };
        }
        return f;
    }
}
