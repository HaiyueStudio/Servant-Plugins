using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;

internal static partial class App {
    // Administrative operations are never reachable through the desktop tool RPC.
    static string Perform(string op,string arg,string scope){
        throw new InvalidOperationException("请打开项目授权中心确认。");
    }
    internal sealed class Pairing {
        public long id{get;set;}
        public string code{get;set;}
        public string scope{get;set;}
        public string name{get;set;}
        public string mode{get;set;}
        public long expires{get;set;}
        public bool bound{get;set;}
        public bool paired{get;set;}
        public bool work{get;set;}
        public bool paused{get;set;}
        public long revision{get;set;}
        public long contacted{get;set;}
        public int inbox{get;set;}
        public int outbox{get;set;}
        public string Identity {get{return scope+"  /  "+name;}}
    }
    sealed class Data {
        public string check{get;set;}
        public long checkUntil{get;set;}
        public string configState{get;set;}
        public bool bound{get;set;}
        public string mode{get;set;}
        public long expires{get;set;}
        public long contacted{get;set;}
        public Usage[] events{get;set;}
        public Pairing[] pending{get;set;}
        public Pairing[] grants{get;set;}
        public object config{get;set;}
        public Mail[] items{get;set;}
        public string text{get;set;}
        public long number{get;set;}
        public bool replay{get;set;}
        public string state{get;set;}
    }
    sealed class Answer {
        public bool ok{get;set;}
        public string message{get;set;}
        public Data data{get;set;}
    }
    static Data Admin(object request){
        var exe=Path.Combine(Path.GetDirectoryName(typeof(App).Assembly.Location),"servant-tools.exe");
        var info=new ProcessStartInfo(exe,"--project-manage"){
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,
            RedirectStandardOutput=true,StandardOutputEncoding=Utf8,RedirectStandardError=true};
        var serializer=new JavaScriptSerializer{MaxJsonLength=1048576,RecursionLimit=20};
        using(var p=Process.Start(info)){
            try{
                var output=p.StandardOutput.ReadToEndAsync();
                var errors=p.StandardError.ReadToEndAsync();
                byte[] data=Utf8.GetBytes(serializer.Serialize(request));
                p.StandardInput.BaseStream.Write(data,0,data.Length);
                p.StandardInput.Close();
                if(!p.WaitForExit(4500)||!Task.WaitAll(new Task[]{output,errors},1500))
                    throw new TimeoutException("授权服务没有响应。");
                if(p.ExitCode!=0)throw new InvalidOperationException("授权服务不可用，请检查本机工具安装。");
                var answer=serializer.Deserialize<Answer>(output.Result);
                if(!answer.ok)throw new InvalidOperationException(answer.message);
                return answer.data;
            }finally{if(!p.HasExited)p.Kill();}
        }
    }
    static string When(long epoch){
        return epoch==0?"尚未连接":new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc).AddSeconds(epoch)
            .ToLocalTime().ToString("MM-dd HH:mm:ss");
    }
    static string Mode(string mode){
        return mode=="in"?"桌宠只收":mode=="out"?"桌宠只发":"双向收发";
    }
    static ListView ProjectList(Form form,int y,int height,string name,string[] labels,int[] widths){
        var list=Place(form,new ListView{View=View.Details,MultiSelect=false,FullRowSelect=true,
            HideSelection=false,HeaderStyle=ColumnHeaderStyle.Nonclickable,BorderStyle=BorderStyle.FixedSingle,
            AccessibleName=name},24,y,904,height,"");
        for(int i=0;i<labels.Length;i++)list.Columns.Add(labels[i],widths[i]);
        return list;
    }
    static Pairing Selection(ListView list){
        return list.SelectedItems.Count==1?list.SelectedItems[0].Tag as Pairing:null;
    }
    static Form Desktop(){
        return ProjectForm((form,message)=>MessageBox.Show(form,message,"请核对授权范围",MessageBoxButtons.OKCancel,
            MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.OK);
    }
    internal static Form ProjectForm(Func<Form,string,bool> confirm){
        var f=Panel("项目授权中心",676);
        f.ClientSize=new Size(952,676);f.MinimizeBox=true;
        f.Controls[0].Width=284;
        var toggle=ButtonAt(f,"暂停收发",329,14,144);
        toggle.AccessibleName="暂停或恢复配对授权";
        var diagnose=ButtonAt(f,"连接诊断",487,14,141);
        var watch=ButtonAt(f,"后台监听指令",642,14,160);
        var refresh=ButtonAt(f,"刷新",817,14,111);
        Place(f,new Label(),24,62,900,30,"先在桌宠输入 /tools 配对项目 代号，然后刷新。只批准与气泡中核对码、角色范围和项目代号一致的请求。");
        var pending=ProjectList(f,94,103,"待确认请求",new[]{"待确认 · 核对码","角色 / 本地项目","项目代号","失效时间"},new[]{172,322,207,175});
        var mode=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,AccessibleName="收发方向"},24,215,240,31,"");
        mode.Items.AddRange(new[]{"桌宠只收 · 对端投递","桌宠只发 · 对端取件","双向收发"});mode.SelectedIndex=0;
        var ttl=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,AccessibleName="授权时间"},275,215,159,31,"");
        ttl.Items.AddRange(new[]{"15 分钟","1 小时","8 小时","24 小时"});ttl.SelectedIndex=0;
        var attach=ButtonAt(f,"接入工作会话",448,209,178);
        var allow=ButtonAt(f,"核对并批准",641,209,150);
        var dismiss=ButtonAt(f,"拒绝",803,209,125);
        var restrict=Place(f,new CheckBox{AccessibleName="启用目录限制"},24,258,172,31,"限定单个工作目录");
        var root=Place(f,new TextBox{AccessibleName="项目目录",MaxLength=500},199,260,405,31,"");
        Place(f,new Label(),618,260,310,32,"可选，需对端支持 MCP roots/list");
        var grants=ProjectList(f,303,136,"生效中的授权",
            new[]{"已授权 · 角色范围","项目代号","桌宠方向","待收 / 待送","连接状态 / 时间","有效至"},new[]{177,135,110,107,171,173});
        var connect=ButtonAt(f,"查看连接配置",24,455,176);
        var revoke=ButtonAt(f,"撤销并清空",213,455,156);
        var mail=ButtonAt(f,"项目收发",383,455,133);
        var status=Place(f,new Label(),530,459,398,48,"载入本机配对记录…");
        var output=Place(f,new TextBox{Multiline=true,ReadOnly=true,BackColor=Color.White,
            AccessibleName="本机 MCP 配置或后台监听指令",ScrollBars=ScrollBars.Vertical},24,509,904,86,"");
        Place(f,new Label(),24,608,907,64,"「接入工作会话」绑定本机 ChatGPT 的 Codex 会话。选中下表的授权可重新连接。「核对并批准」用于其他受信任的本机 MCP 对端，配置请勿分享。信箱代号不能证明云端项目身份。");
        foreach(var button in new[]{attach,toggle,diagnose,watch,revoke,mail,connect,allow,dismiss}){
            var background=button.BackColor;
            button.EnabledChanged+=(o,e)=>button.BackColor=button.Enabled?background:Color.FromArgb(221,230,236);
        }
        bool busy=false;
        Action ready=()=>{
            refresh.Enabled=!busy;
            pending.Enabled=grants.Enabled=mode.Enabled=ttl.Enabled=!busy;
            restrict.Enabled=!busy;root.Enabled=restrict.Checked&&!busy;
            attach.Enabled=allow.Enabled=dismiss.Enabled=!busy&&Selection(pending)!=null;
            var row=Selection(grants);
            bool active=!busy&&row!=null&&!row.paused;
            revoke.Enabled=!busy&&row!=null;
            toggle.Enabled=!busy&&row!=null&&row.paired;
            toggle.Text=row!=null&&row.paused?"恢复收发":"暂停收发";
            diagnose.Enabled=active&&!row.work;
            mail.Enabled=active;
            connect.Text=row!=null&&row.work?"连接工作会话":"查看连接配置";
            connect.Enabled=active&&row.paired;
            watch.Enabled=active&&(row.mode=="in"||row.mode=="both");
        };
        // Produce only a command preview. Never access the clipboard or start a subscription.
        watch.Click+=(o,e)=>{
            var row=Selection(grants);
            if(busy||row==null||row.paused||(row.mode!="in"&&row.mode!="both"))return;
            output.Clear();
            if(row.expires<=DateTimeOffset.UtcNow.ToUnixTimeSeconds()){
                status.Text="授权已过期，请刷新。";
                return;
            }
            output.Text="/tools 后台监听 "+row.name;
            output.SelectAll();output.Focus();
            status.Text="仅提示待取数量。请核对 /tools 当前范围 为 "+row.scope+" 后再复制指令。";
        };
        attach.Click+=(o,e)=>{
            var row=Selection(pending);
            if(row==null||busy)return;
            output.Clear();
            string direction=new[]{"in","out","both"}[mode.SelectedIndex];
            int duration=new[]{900,3600,28800,86400}[ttl.SelectedIndex];
            var dialog=WorkForm(row,direction,duration,restrict.Checked?root.Text.Trim():"",confirm);
            dialog.FormClosed+=(sender,args)=>{if(!f.IsDisposed)refresh.PerformClick();};
            dialog.Show(f);
            refresh.PerformClick();
        };
        diagnose.Click+=(o,e)=>{
            var row=Selection(grants);
            if(row==null||busy)return;
            output.Clear();
            using(var dialog=ActivityForm(row,confirm))dialog.ShowDialog(f);
            refresh.PerformClick();
        };
        mail.Click+=(o,e)=>{
            var row=Selection(grants);
            if(row==null||busy)return;
            output.Clear();
            using(var dialog=Mailbox(row,confirm))dialog.ShowDialog(f);
            refresh.PerformClick();
        };
        restrict.CheckedChanged+=(o,e)=>ready();
        pending.SelectedIndexChanged+=(o,e)=>ready();
        grants.SelectedIndexChanged+=(o,e)=>{output.Clear();ready();};
        f.FormClosing+=(o,e)=>{if(busy)e.Cancel=true;};
        Action<Data> render=data=>{
            pending.Items.Clear();grants.Items.Clear();output.Clear();
            foreach(var row in data.pending){
                pending.Items.Add(new ListViewItem(new[]{row.code,row.scope,row.name,When(row.expires)}){Tag=row});
            }
            foreach(var row in data.grants){
                var item=new ListViewItem(new[]{row.scope,row.name,Mode(row.mode)+(row.bound?" · 限":""),row.inbox+" / "+row.outbox,
                    row.paused?"已暂停":row.work?"工作会话":row.paired?When(row.contacted):"手动配对",When(row.expires)}){Tag=row};
                if(row.paused){
                    item.ForeColor=Color.FromArgb(120,71,5);
                    item.BackColor=Color.FromArgb(255,243,215);
                }
                grants.Items.Add(item);
            }
            int paused=data.grants.Count(g=>g.paused);
            status.Text=String.Format("待确认 {0} 项    生效中 {1} 项    已暂停 {2} 项",data.pending.Length,data.grants.Length-paused,paused);
        };
        ready();
        // Another instance can pause/revoke this grant while a launch
        // configuration or background command is selected for copying.
        var checkPreview=new Timer{Interval=2500};
        bool checking=false;
        checkPreview.Tick+=async(o,e)=>{
            if(checking||busy||output.TextLength==0)return;
            var selection=Selection(grants);
            if(selection==null){output.Clear();return;}
            checking=true;
            try{
                bool valid=false;
                try{
                    var data=await Task.Run(()=>Admin(new{op="list"}));
                    valid=data.grants.Any(g=>g.id==selection.id&&g.scope==selection.scope&&
                        g.name==selection.name&&g.revision==selection.revision&&!g.paused&&
                        g.mode==selection.mode&&g.expires==selection.expires&&g.bound==selection.bound&&
                        g.paired==selection.paired&&g.expires>DateTimeOffset.UtcNow.ToUnixTimeSeconds());
                }catch(Exception){/* A failed recheck must not keep the preview visible. */}
                if(!valid&&!f.IsDisposed&&!busy&&selection==Selection(grants)&&output.TextLength>0){
                    output.Clear();
                    grants.SelectedItems.Clear();
                    status.Text="授权已变更或无法核对，已隐藏预览。请刷新。";
                }
            }finally{checking=false;}
        };
        output.TextChanged+=(o,e)=>checkPreview.Enabled=output.TextLength>0;
        f.Disposed+=(o,e)=>checkPreview.Dispose();
        f.Shown+=(o,e)=>refresh.PerformClick();
        foreach(var button in new[]{refresh,allow,dismiss,connect,revoke,toggle})button.Click+=async(o,e)=>{
            if(busy)return;
            object request=null;
            bool resuming=false;
            if(button==allow||button==dismiss){
                var row=Selection(pending);
                if(row==null)return;
                string direction=new[]{"in","out","both"}[mode.SelectedIndex];
                int duration=new[]{900,3600,28800,86400}[ttl.SelectedIndex];
                string uri=null;
                if(button==allow&&restrict.Checked){
                    string path=root.Text.Trim().TrimEnd('\\');
                    if(!System.Text.RegularExpressions.Regex.IsMatch(path,@"^[A-Za-z]:\\")||
                        path.Substring(3).Split('\\').Any(part=>part.Length==0||part=="."||part==".."||part.EndsWith(" ")||part.EndsWith("."))||
                        path.Contains("/")){
                        status.Text=@"填写完整的 Windows 目录，如 D:\Studio\Demo。";return;
                    }
                    try{uri=new Uri(path,UriKind.Absolute).AbsoluteUri;}
                    catch(UriFormatException){status.Text="项目目录格式无效";return;}
                }
                if(button==allow&&!confirm(f,"核对码    "+row.code+"\n角色范围    "+row.scope+"\n项目代号    "+row.name+
                    "\n权限    "+mode.Text+"\n有效期    "+ttl.Text+
                    (uri==null?"\n未限制客户端目录":"\n只限目录    "+root.Text.Trim()+"\n依赖客户端如实报告唯一的目录。")+
                    "\n\n批准后，本机持有该连接配置的程序可在授权范围内收发。请只在一个受信任的项目里使用。"))return;
                request=new{op=button==allow?"approve":"dismiss",row.code,row.scope,row.name,mode=direction,seconds=duration,root=uri};
            }else if(button==toggle){
                var row=Selection(grants);
                if(row==null||!row.paired)return;
                resuming=row.paused;
                string caption=resuming?"恢复收发":"暂停收发";
                string detail=row.work
                    ?(resuming?"恢复后请重新连接工作会话并按需开启监听。":"工作会话将停止同步。已提交到客户端的内容不会被撤回，保留信箱和原到期时间。")
                    :resuming
                    ?"继续使用原配置，需重启对端连接并重新开启监听。\n原配置的所有持有者都能重新连接。若已不再信任，请撤销。"
                    :"保留信箱、回执和原到期时间。到期仍会清空。\n暂停会停用对端连接与此前的待确认指令，不会撤回已显示或保存的内容。";
                if(!confirm(f,caption+"    "+row.Identity+"\n"+Mode(row.mode)+(row.bound?"    已限制目录":"    未限定目录")+
                    "\n有效至    "+When(row.expires)+"\n\n"+detail+"\n\n确认"+caption+"？"))return;
                request=new{op=resuming?"resume":"pause",row.id,row.scope,row.name,row.mode,row.expires,row.bound,row.revision};
            }else if(button==connect||button==revoke){
                var row=Selection(grants);
                if(row==null)return;
                if(button==connect&&row.work){
                    output.Clear();
                    var dialog=WorkForm(row,row.mode,0,"",confirm);
            dialog.FormClosed+=(sender,args)=>{if(!f.IsDisposed)refresh.PerformClick();};
            dialog.Show(f);
                    refresh.PerformClick();
                    return;
                }
                if(button==revoke&&!confirm(f,"撤销 "+row.Identity+" 的授权？\n该配置将停止工作，所有未确认收发消息会一起清空。"))return;
                request=new{op=button==connect?"config":"revoke",row.id,row.scope,row.name,row.revision};
            }
            busy=true;ready();output.Clear();status.Text="正在核对本机记录…";
            try{
                Data outcome=null;
                if(request!=null)outcome=await Task.Run(()=>Admin(request));
                if(button==connect){
                    output.Text=Json.Serialize(outcome.config);
                    output.SelectAll();output.Focus();
                    status.Text="配置已选中。按 Ctrl+C 手动复制。撤销后原配置失效。";
                }else{
                    render(await Task.Run(()=>Admin(new{op="list"})));
                    if(button==allow){
                        mode.SelectedIndex=0;ttl.SelectedIndex=0;root.Clear();restrict.Checked=false;
                        status.Text="已批准。请在下表选择对应授权，查看连接配置。";
                    }
                    if(button==toggle)status.Text=resuming?"已恢复。请重启对端连接，按需重新开启监听。":"已暂停。原到期时间不变，届时清空信箱。";
                    if(button==revoke)status.Text="已撤销并清空该信箱。";
                }
            }catch(Exception ex){status.Text=ex.Message;}
            finally{busy=false;ready();}
        };
        return f;
    }
}
