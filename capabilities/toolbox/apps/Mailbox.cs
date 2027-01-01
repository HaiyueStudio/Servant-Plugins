using System;
using System.Drawing;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    sealed class Mail {
        public long id{get;set;}
        public long time{get;set;}
        public long taken{get;set;}
        public bool inbound{get;set;}
        public string state{get;set;}
        public bool Pending {get{return state=="waiting"||state=="taken"||state=="legacy";}}
        public string Label {get{
            switch(state){
                case "waiting":return inbound?"待收件":"等待对端取件";
                case "taken":return inbound?"已取出，待确认":"对端已取出，待确认";
                case "confirmed":return inbound?"已确认收件":"对端已确认";
                case "withdrawn":return "已撤回";
                default:return "旧版，取件状态未知";
            }
        }}
    }

    // The list contains metadata only. Bodies are obtained on demand. Every
    // operation includes the original grant id, scope and project name.
    internal static Form Mailbox(Pairing row,Func<Form,string,bool> confirm) {
        var f=Panel("项目收发",654);
        f.ClientSize=new Size(952,654);
        var reload=ButtonAt(f,"刷新记录",790,15,138);
        var identity=Place(f,new Label{AutoEllipsis=true},24,63,904,30,
            row.Identity+"    ·    "+Mode(row.mode)+"    ·    有效至 "+When(row.expires));
        identity.AccessibleName="授权范围";
        var list=ProjectList(f,101,157,"收发记录",
            new[]{"编号","方向","状态","排队或结算时间","首次取件时间"},
            new[]{102,90,264,208,205});
        var show=ButtonAt(f,"查看正文",24,271,128);
        var ack=ButtonAt(f,"确认收件",165,271,128);
        var cancel=ButtonAt(f,"撤回发件",306,271,128);
        var status=Place(f,new Label{AccessibleName="收发状态"},453,269,475,53,"正在核对授权…");
        var detail=Place(f,new Label(),24,331,433,30,"正文预览");
        Place(f,new Label(),484,331,444,30,"发件草稿    ·    仅保留在本窗口");
        var preview=Place(f,new TextBox{ReadOnly=true,Multiline=true,BackColor=Color.White,
            ScrollBars=ScrollBars.Vertical,AccessibleName="正文预览"},24,364,439,151,"");
        var draft=Place(f,new TextBox{Multiline=true,MaxLength=4096,AcceptsReturn=true,
            ScrollBars=ScrollBars.Vertical,AccessibleName="发件草稿"},484,364,444,151,"");
        var review=ButtonAt(f,"预览发件",484,528,131);
        var post=ButtonAt(f,"确认投递",627,528,131);
        var size=Place(f,new Label(),769,537,159,30,"");
        Place(f,new Label(),24,525,439,56,"查看收件会标记为已取出。确认后移除正文。\n只有对端尚未取出的新版发件可以撤回。");
        Place(f,new Label(),24,592,904,55,"这里只操作当前授权的本地信箱。取件表示程序已取得消息，不代表真人已读。正文只作显示，切勿执行来源不明的指令或转发敏感信息。");
        bool busy=false,syncing=false,live=false,expired=false,rendering=false;
        string reviewed=null,requestId=null;
        long shown=0;
        var timer=new Timer{Interval=1000};
        int tick=0;
        Func<Mail> selected=()=>list.SelectedItems.Count==1?list.SelectedItems[0].Tag as Mail:null;
        Func<bool> ended=()=>DateTime.UtcNow>=new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc).AddSeconds(row.expires);
        Action hide=()=>{
            reviewed=null;shown=0;detail.Text="正文预览";preview.Clear();
        };
        Action enable=()=>{
            bool ready=!busy&&!expired&&live;
            var msg=selected();
            reload.Enabled=!busy&&!expired;
            list.Enabled=ready;
            show.Enabled=ready&&msg!=null&&msg.Pending;
            cancel.Enabled=ready&&msg!=null&&!msg.inbound&&msg.state=="waiting";
            ack.Enabled=ready&&msg!=null&&msg.inbound&&msg.state=="taken"&&shown==msg.id;
            // A background metadata refresh must not interrupt the IME or move focus.
            draft.Enabled=(ready||syncing)&&live&&!expired&&row.mode!="in";
            int bytes=Encoding.UTF8.GetByteCount(draft.Text);
            size.Text=bytes+" / 4096 字节";
            review.Enabled=ready&&draft.Enabled&&bytes<=4096&&!String.IsNullOrWhiteSpace(draft.Text);
            post.Enabled=review.Enabled&&reviewed!=null&&reviewed==draft.Text;
        };
        Action expire=()=>{
            expired=true;live=false;timer.Stop();hide();list.Items.Clear();draft.Clear();
            status.Text="授权已到期，请关闭窗口并重新配对。";enable();
        };
        Action<Data> render=data=>{
            var previous=selected();
            rendering=true;
            list.BeginUpdate();
            try{
                list.Items.Clear();
                foreach(var msg in data.items){
                    var item=new ListViewItem(new[]{"#"+msg.id,msg.inbound?"收件":"发件",msg.Label,
                        When(msg.time),msg.taken>0?When(msg.taken):"—"}){Tag=msg};
                    list.Items.Add(item);
                    if(previous!=null&&previous.id==msg.id)item.Selected=true;
                }
                var active=selected();
                if(shown!=0&&(active==null||active.id!=shown||!active.Pending))hide();
            }finally{list.EndUpdate();rendering=false;}
        };
        list.SelectedIndexChanged+=(o,e)=>{if(!rendering){hide();enable();}};
        draft.TextChanged+=(o,e)=>{requestId=null;hide();enable();};
        review.Click+=(o,e)=>{
            if(ended()){expire();return;}
            hide();reviewed=draft.Text;
            if(requestId==null)requestId=Guid.NewGuid().ToString("N");
            preview.Text=reviewed;
            detail.Text="将投递到 "+row.name;
            status.Text="请核对左侧全文。确认投递后，对端即可取件。";
            enable();
        };
        Func<string,Task> act=async action=>{
            if(busy||expired)return;
            if(ended()){expire();return;}
            var msg=selected();
            if(action=="preview"||action=="receive"||action=="withdraw"){
                if(msg==null||!msg.Pending)return;
                if(action=="receive"&&(!msg.inbound||msg.id!=shown))return;
                if(action=="withdraw"&&(msg.inbound||msg.state!="waiting"))return;
            }
            if(action=="post"&&(reviewed==null||reviewed!=draft.Text||requestId==null))return;
            bool quiet=action=="sync";
            syncing=quiet;busy=true;enable();
            try{
                if(action=="post"&&!confirm(f,"将左侧已核对的正文加入本地发件箱？\n"+row.Identity+
                    "\n确认后对端即可取件。已取出的消息无法撤回。"))return;
                if(action=="withdraw"&&!confirm(f,"撤回尚未取出的发件 #"+msg.id+"？\n"+row.Identity))return;
                if(action=="receive"&&!confirm(f,"确认收件 #"+msg.id+" 并清除正文？\n"+row.Identity))return;
                if(expired||ended()){expire();return;}
                var identityRequest=new{op="history",row.id,row.name,row.scope};
                Data result=null;
                if(!quiet&&action!="history"){
                    object req=action=="post"?(object)new{op=action,row.id,row.name,row.scope,text=reviewed,requestId=requestId}:
                        new{op=action,row.id,row.name,row.scope,message=msg.id,msg.inbound};
                    result=await Task.Run(()=>Admin(req));
                    if(action=="post")draft.Clear();
                }
                var data=await Task.Run(()=>Admin(identityRequest));
                if(f.IsDisposed)return;
                if(expired||ended()){expire();return;}
                live=true;
                render(data);
                if(action=="preview"){
                    var stillVisible=selected();
                    hide();
                    if(stillVisible!=null&&stillVisible.Pending&&stillVisible.id==msg.id){
                        preview.Text=result.text.Replace("\r\n","\n").Replace('\r','\n').Replace("\n","\r\n");
                        shown=msg.id;
                        detail.Text=(msg.inbound?"收件":"发件")+" #"+msg.id;
                        status.Text=msg.inbound?"正文已取出。请按顺序确认收件。":"正在查看本地发件，不会替对端确认。";
                    }else status.Text="这条消息的状态已更新。";
                }else if(action=="post"){
                    hide();status.Text=(result.replay?"已核对原投递":"已加入发件箱")+" #"+result.number;
                }else if(action=="withdraw"||action=="receive"){
                    hide();status.Text=action=="withdraw"?"已撤回发件。":"已确认收件，正文已清除。";
                }else if(!quiet){
                    status.Text="待处理 "+data.items.Count(m=>m.Pending)+" 项    ·    回执 "+data.items.Count(m=>!m.Pending)+" 条";
                }
            }catch(Exception ex){
                if(f.IsDisposed)return;
                hide();list.Items.Clear();live=false;
                status.Text="请刷新核对。"+ex.Message;
            }finally{
                syncing=false;busy=false;
                if(!f.IsDisposed)enable();
            }
        };
        reload.Click+=async(o,e)=>await act("history");
        show.Click+=async(o,e)=>await act("preview");
        ack.Click+=async(o,e)=>await act("receive");
        cancel.Click+=async(o,e)=>await act("withdraw");
        post.Click+=async(o,e)=>await act("post");
        timer.Tick+=async(o,e)=>{
            if(ended()){expire();return;}
            if(++tick%6==0&&live&&!busy&&f.Visible&&f.WindowState!=FormWindowState.Minimized)await act("sync");
        };
        f.Shown+=async(o,e)=>{timer.Start();await act("history");};
        f.FormClosing+=(o,e)=>{if(busy)e.Cancel=true;};
        f.FormClosed+=(o,e)=>timer.Dispose();
        enable();
        return f;
    }
}
