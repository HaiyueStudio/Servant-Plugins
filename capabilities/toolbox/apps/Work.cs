using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    sealed class WorkReply {
        public bool ok{get;set;}
        public string message{get;set;}
        public WorkData data{get;set;}
    }
    sealed class WorkData {
        public WorkData[] threads{get;set;}
        public string thread{get;set;}
        public string cwd{get;set;}
        public string project{get;set;}
        public string accountTag{get;set;}
        public long updated{get;set;}
        public long expires{get;set;}
        public long number{get;set;}
        public string text{get;set;}
        public string token{get;set;}
        public int received{get;set;}
        public bool unknown{get;set;}
        public bool running{get;set;}
        public string state{get;set;}
        public override string ToString(){return When(updated)+"    "+thread;}
        public string Target {get{return cwd+"\r\n"+thread+"    ·    账号校验 "+accountTag+
            (String.IsNullOrEmpty(project)?"    ·    按目录绑定":"    ·    项目 "+project);}}
    }
    sealed class WorkClient:IDisposable {
        Process broker;
        public async Task<WorkData> Call(object request){
            if(broker==null){
                var path=Path.Combine(Path.GetDirectoryName(typeof(App).Assembly.Location),"servant-tools.exe");
                broker=Process.Start(new ProcessStartInfo(path,"--work-link"){
                    UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,
                    RedirectStandardOutput=true,StandardOutputEncoding=Utf8,RedirectStandardError=true});
                broker.BeginErrorReadLine();
            }
            var bytes=Utf8.GetBytes(Json.Serialize(request)+"\n");
            await broker.StandardInput.BaseStream.WriteAsync(bytes,0,bytes.Length);
            await broker.StandardInput.BaseStream.FlushAsync();
            var line=broker.StandardOutput.ReadLineAsync();
            if(await Task.WhenAny(line,Task.Delay(60000))!=line){
                Dispose();
                throw new TimeoutException("客户端超时。请先核对客户端再处理未决发件。");
            }
            var raw=await line;
            if(String.IsNullOrEmpty(raw))throw new IOException("请检查 ChatGPT 工作区安装与登录，关闭此窗口后重连。");
            var res=Json.Deserialize<WorkReply>(raw);
            if(!res.ok)throw new InvalidOperationException(res.message);
            return res.data;
        }
        public void Dispose(){
            if(broker==null)return;
            try{
                broker.StandardInput.Close();
                if(!broker.WaitForExit(650))broker.Kill();
            }catch(Exception){}finally{broker.Dispose();broker=null;}
        }
    }

    internal static Form WorkForm(Pairing row,string direction,int seconds,string initial,Func<Form,string,bool> confirm){
        bool pairing=seconds>0,busy=false,closed=false;
        var f=Panel("ChatGPT   /   Codex 工作会话",660);
        f.ClientSize=new Size(840,660);
        f.MinimizeBox=true;
        var client=new WorkClient();
        var timer=new Timer{Interval=5000};
        var identity=Place(f,new TextBox{ReadOnly=true,BorderStyle=BorderStyle.None},24,60,790,28,
            row.Identity+"    ·    "+Mode(direction)+(pairing?"    ·    核对码 "+row.code+"    ·    "+seconds/60+" 分钟":"    ·    有效至 "+When(row.expires)));
        identity.AccessibleName="工作会话信箱";
        Place(f,new Label(),24,94,790,27,pairing?"选择本机工作目录。只列出该目录下当前账号最近 50 条未归档会话，不导入历史。":"重新连接已核对的账号、目录和会话。将接替此信箱原有的同步窗口。");
        var folder=Place(f,new TextBox{MaxLength=1024,AccessibleName="工作目录"},24,124,651,30,initial);
        var pick=ButtonAt(f,"选目录",689,117,125);
        var filter=Place(f,new TextBox{MaxLength=96,AccessibleName="可选会话编号"},24,171,480,30,"");
        Place(f,new Label(),512,174,161,28,"选填 UUID 或链接");
        var list=ButtonAt(f,"查询会话",689,163,125);
        var choices=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,AccessibleName="匹配的工作会话"},24,217,650,32,"");
        var connect=ButtonAt(f,pairing?"确认配对":"重新连接",689,210,125);
        var latest=Place(f,new CheckBox(),24,257,370,28,"包括最后一轮（含已完成）");
        var current=Place(f,new CheckBox(),400,257,410,28,"只追加正在执行的一轮");
        latest.CheckedChanged+=(o,e)=>{if(latest.Checked)current.Checked=false;};
        current.CheckedChanged+=(o,e)=>{if(current.Checked)latest.Checked=false;};
        var target=Place(f,new TextBox{Multiline=true,ReadOnly=true,ScrollBars=ScrollBars.Vertical,AccessibleName="已选目标"},24,293,790,65,"");
        var status=Place(f,new Label{ForeColor=Color.FromArgb(10,91,86),AccessibleName="同步状态"},24,366,790,48,
            pairing?"查询后请选择一条会话，核对目录和完整编号。":"点「重新连接」后开始同步。");
        var preview=ButtonAt(f,"核对待发",24,414,154);
        var send=ButtonAt(f,"确认发到客户端",192,414,193);
        var endWait=ButtonAt(f,"结束等待",395,414,126);
        var sync=ButtonAt(f,"立即同步",531,414,133);
        var stop=ButtonAt(f,"断开并关闭",677,414,137);
        var body=Place(f,new TextBox{Multiline=true,ReadOnly=true,ScrollBars=ScrollBars.Vertical,AccessibleName="待发正文"},24,465,790,107,"");
        Place(f,new Label(),24,584,792,69,"保持此窗口开启即可同步。桌宠端用 /tools 监听项目 "+row.name+" 接收新回复。\n发件需逐条确认，使用目标会话的模型和工具权限，可能消耗额度。断开不会撤回客户端已收内容。");
        WorkData active=null,draft=null;
        int total=0;
        DateTime deadline=DateTime.MinValue;
        Action clearDraft=()=>{body.Clear();draft=null;};
        Action ready=()=>{
            bool idle=!busy&&!closed;
            bool choosing=idle&&active==null&&pairing;
            folder.Enabled=choosing&&String.IsNullOrEmpty(initial);
            pick.Enabled=folder.Enabled;
            filter.Enabled=choosing;
            list.Enabled=choosing&&folder.Text.Trim().Length>0;
            choices.Enabled=choosing&&choices.Items.Count>0;
            connect.Enabled=idle&&active==null&&(!pairing||choices.SelectedItem!=null);
            current.Enabled=latest.Enabled=idle&&active==null&&direction!="out";
            preview.Enabled=idle&&active!=null&&direction!="in";
            sync.Enabled=idle&&active!=null;
            send.Text=draft!=null&&draft.unknown?"核实已收到":"确认发到客户端";
            send.Enabled=preview.Enabled&&draft!=null;
            endWait.Visible=draft!=null&&draft.unknown;
            endWait.Enabled=send.Enabled&&endWait.Visible;
            stop.Enabled=!busy;
            if(active!=null&&idle)timer.Start();
        };
        foreach(var button in new[]{pick,list,connect,preview,send,endWait,sync,stop}){
            var color=button.BackColor;
            button.EnabledChanged+=(o,e)=>button.BackColor=button.Enabled?color:Color.FromArgb(221,230,236);
        }
        Action reset=()=>{choices.Items.Clear();target.Clear();ready();};
        folder.TextChanged+=(o,e)=>reset();
        filter.TextChanged+=(o,e)=>reset();
        choices.SelectedIndexChanged+=(o,e)=>{
            var choice=choices.SelectedItem as WorkData;
            target.Text=choice==null?"":choice.Target;
            ready();
        };
        pick.Click+=(o,e)=>{
            using(var dialog=new FolderBrowserDialog{Description="选择已授权的本机工作目录",ShowNewFolderButton=false})
                if(dialog.ShowDialog(f)==DialogResult.OK)folder.Text=dialog.SelectedPath;
        };
        Func<string,Task> execute=async op=>{
            if(closed||busy)return;
            timer.Stop();
            busy=true;
            ready();
            try{
                if(op=="list"){
                    reset();
                    status.Text="正在核对客户端和目录…";
                    var items=await client.Call(new{op,row.code,row.scope,row.name,cwd=folder.Text.Trim(),thread=filter.Text.Trim()});
                    foreach(var item in items.threads)choices.Items.Add(item);
                    choices.SelectedIndex=-1;
                    status.Text=choices.Items.Count==0?"未找到可用会话。检查目录或先在客户端新建本地工作会话。":"请选择一条会话，核对完整编号和目录。";
                }else if(op=="connect"){
                    var choice=choices.SelectedItem as WorkData;
                    bool include=latest.Checked, ongoing=current.Checked;
                    if(!confirm(f,(pairing?"配对并连接":"重新连接")+"    "+identity.Text+"\n"+
                        (pairing?choice.Target:"仅限原来绑定的工作会话")+"\n\n"+
                        (include?"包括最后一轮的最终回复。":ongoing?"仅追加客户端标为进行中的最后一轮。":"不导入已有轮次。")+
                        "\n关闭窗口会停止同步。发件仍须逐条确认。"))return;
                    status.Text="正在核对授权…";
                    if(pairing)active=await client.Call(new{op="pair",row.code,row.scope,row.name,mode=direction,seconds,
                        cwd=choice.cwd,thread=choice.thread,latest=include,current=ongoing,confirm=true});
                    else active=await client.Call(new{op="open",row.id,row.scope,row.name,row.revision,latest=include,current=ongoing,confirm=true});
                    target.Text=active.Target;
                    status.Text="已连接，授权至 "+When(active.expires)+"。每 5 秒检查一次。";
                }else if(op=="preview"){
                    clearDraft();
                    draft=await client.Call(new{op,inspect=true});
                    deadline=DateTime.UtcNow.AddMinutes(2);
                    body.Text=draft.text;
                    status.Text=draft.unknown?"#"+draft.number+" 上次发送结果未知。请先在客户端核对，不会重发。":"待发 #"+draft.number+"。请核对全部正文，两分钟内确认。";
                }else if(op=="end_wait"){
                    if(draft==null||!draft.unknown)return;
                    if(!confirm(f,"结束本地等待 #"+draft.number+"？\n"+active.Target+
                        "\n送达状态仍为未知。将删除本机待发正文并解除后续发件阻塞。不会撤回、重发或确认已收到。"))return;
                    var ended=draft;
                    clearDraft();
                    await client.Call(new{op,ended.number,ended.token,thread=active.thread,confirm=true});
                    status.Text="已结束等待 #"+ended.number+"，送达未知。请勿重复发送。";
                }else if(op=="send"){
                    if(draft.unknown){
                        if(!confirm(f,"已在目标会话中核实收到 #"+draft.number+"？\n"+active.Target+
                            "\n只在本机确认这条消息，并解除后续发件阻塞。不会再次发送。"))return;
                        var checkedItem=draft;
                        clearDraft();
                        await client.Call(new{op="resolve",checkedItem.number,checkedItem.token,thread=active.thread,received=true});
                        status.Text="已人工核实 #"+checkedItem.number+"，没有重发。";
                        return;
                    }
                    if(!confirm(f,"发送 #"+draft.number+" 到此工作会话？\n"+row.Identity+"\n"+active.Target+
                        "\n\n将提交已预览的全部正文。客户端可能调用工具并消耗账号额度。"))return;
                    var ticket=draft;
                    clearDraft();
                    await client.Call(new{op,ticket.number,ticket.token,thread=active.thread,confirm=true});
                    status.Text="客户端队列已接收 #"+ticket.number+"。是否开始运行请查看客户端，请勿重复提交。";
                }else{
                    var result=await client.Call(new{op="poll"});
                    if(DateTime.UtcNow>=deadline)clearDraft();
                    total+=result.received;
                    if(draft==null)status.Text="已连接    ·    "+DateTime.Now.ToString("HH:mm:ss")+"    ·    本次收到 "+total+
                        " 条    ·    "+(result.running?"正在执行":result.state=="waiting"?"等待最终回复":"已核对")
                        +"    ·    有效至 "+When(active.expires);
                }
            }catch(Exception error){
                clearDraft();
                status.Text=error.Message;
                if(op=="poll"||op=="send"||error is IOException||error is TimeoutException){
                    closed=true;target.Clear();client.Dispose();
                    status.Text+="  已停止，请关闭后重连。";
                }
            }finally{busy=false;ready();}
        };
        list.Click+=async(o,e)=>await execute("list");
        connect.Click+=async(o,e)=>await execute("connect");
        preview.Click+=async(o,e)=>await execute("preview");
        endWait.Click+=async(o,e)=>await execute("end_wait");
        send.Click+=async(o,e)=>await execute("send");
        sync.Click+=async(o,e)=>await execute("poll");
        timer.Tick+=async(o,e)=>await execute("poll");
        stop.Click+=(o,e)=>f.Close();
        f.FormClosing+=(o,e)=>{if(busy&&e.CloseReason==CloseReason.UserClosing)e.Cancel=true;};
        f.FormClosed+=(o,e)=>{closed=true;timer.Dispose();client.Dispose();};
        ready();
        return f;
    }
}
