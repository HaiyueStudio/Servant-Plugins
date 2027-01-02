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
        public long replyTo{get;set;}
        public long thread{get;set;}
        public bool CanReply {get{return inbound&&(state=="taken"||state=="confirmed");}}
        public long taken{get;set;}
        public bool inbound{get;set;}
        public string state{get;set;}
        public bool Pending {get{return state=="waiting"||state=="taken"||state=="legacy";}}
        public string Label {get{
            switch(state){
                case "waiting":return inbound?"待收件":"等待对端取件";
                case "taken":return inbound?"已取出，待确认":"对端已取出，待确认";
                case "confirmed":return inbound?"已确认收件":"对端已确认";
                case "unknown":return "已结束等待，送达未知";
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
        var firstMail=ButtonAt(f,"最早收件",182,15,138);
        var original=ButtonAt(f,"定位原件",334,15,138);
        var reply=ButtonAt(f,"关联回复",486,15,138);
        var group=ButtonAt(f,"本组往来",638,15,138);
        var reload=ButtonAt(f,"刷新记录",790,15,138);
        var identity=Place(f,new Label{AutoEllipsis=true},24,63,904,30,
            row.Identity+"    ·    "+Mode(row.mode)+"    ·    有效至 "+When(row.expires));
        identity.AccessibleName="授权范围";
        var list=ProjectList(f,101,157,"收发记录",
            new[]{"编号","方向","回复给","状态","排队或结算时间","首次取件时间"},
            new[]{100,66,103,220,198,186});
        var show=ButtonAt(f,"查看正文",24,271,128);
        var ack=ButtonAt(f,"确认收件",165,271,128);
        var cancel=ButtonAt(f,"撤回发件",306,271,128);
        var status=Place(f,new Label{AccessibleName="收发状态"},453,269,475,53,"正在核对授权…");
        var detail=Place(f,new Label(),24,331,433,30,"正文预览");
        var heading=Place(f,new Label{AccessibleName="草稿目标"},484,331,444,30,"");
        var preview=Place(f,new TextBox{ReadOnly=true,Multiline=true,BackColor=Color.White,
            ScrollBars=ScrollBars.Vertical,AccessibleName="正文预览"},24,364,439,151,"");
        var draft=Place(f,new TextBox{Multiline=true,MaxLength=4096,AcceptsReturn=true,
            ScrollBars=ScrollBars.Vertical,AccessibleName="发件草稿"},484,364,444,151,"");
        var review=ButtonAt(f,"预览发件",484,528,131);
        var post=ButtonAt(f,"确认投递",627,528,131);
        var size=Place(f,new Label(),769,537,159,30,"");
        var word=ButtonAt(f,"另存文档",24,528,131);
        var tasks=ButtonAt(f,"挑选待办",167,528,131);
        Place(f,new Label(),310,524,150,58,"查看即取件。\n确认后清除正文。");
        Place(f,new Label(),24,592,904,55,"这里只操作当前授权的本地信箱。取件表示程序已取得消息，不代表真人已读。正文只作显示，切勿执行来源不明的指令或转发敏感信息。");
        bool busy=false,syncing=false,live=false,expired=false,rendering=false;
        string reviewed=null,requestId=null;
        long shown=0,replyTo=0,thread=0;
        Mail[] records=new Mail[0];
        Func<Mail> replyTarget=()=>records.FirstOrDefault(m=>m.id==replyTo&&m.CanReply);
        Func<Mail> oldest=()=>records.FirstOrDefault(m=>m.inbound&&m.Pending);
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
            word.Enabled=tasks.Enabled=ready&&msg!=null&&msg.inbound&&msg.state=="taken"&&shown==msg.id;
            ack.Enabled=ready&&msg!=null&&msg==oldest()&&msg.state=="taken"&&shown==msg.id;
            var parent=replyTarget();
            bool linked=replyTo>0;
            bool canPost=(!linked||parent!=null)&&(thread==0||parent!=null&&parent.thread==thread);
            reply.Text=linked?"取消关联":"关联回复";
            reply.Enabled=ready&&row.mode=="both"&&(linked||msg!=null&&msg.CanReply);
            firstMail.Enabled=ready&&oldest()!=null;
            original.Enabled=ready&&msg!=null&&msg.replyTo>0&&records.Any(m=>m.id==msg.replyTo);
            group.Text=thread==0?"本组往来":"全部收发";
            group.Enabled=ready&&row.mode=="both"&&(thread!=0||msg!=null);
            heading.Text=linked?"回复收件 #"+replyTo+(parent==null?"   ·   已失效，请取消关联":parent.thread!=thread&&thread!=0?"   ·   请返回全部收发":"   ·   不附带原文"):
                thread!=0?"本组往来   ·   请关联收件后回复":"发件草稿   ·   仅保留在本窗口";
            // A background metadata refresh must not interrupt the IME or move focus.
            draft.Enabled=(ready||syncing)&&live&&!expired&&row.mode!="in";
            int bytes=Encoding.UTF8.GetByteCount(draft.Text);
            size.Text=bytes+" / 4096 字节";
            review.Enabled=ready&&canPost&&draft.Enabled&&bytes<=4096&&!String.IsNullOrWhiteSpace(draft.Text);
            post.Enabled=review.Enabled&&reviewed!=null&&reviewed==draft.Text;
        };
        Action expire=()=>{
            expired=true;live=false;timer.Stop();hide();records=new Mail[0];replyTo=thread=0;list.Items.Clear();draft.Clear();
            status.Text="授权已到期，请关闭窗口并重新配对。";enable();
        };
        Action render=()=>{
            var previous=selected();
            var first=list.TopItem;
            rendering=true;
            list.BeginUpdate();
            try{
                list.Items.Clear();
                var visible=thread==0?records:records.Where(m=>m.thread==thread).OrderBy(m=>m.id).ToArray();
                ListViewItem keep=null;
                foreach(var msg in visible){
                    var item=new ListViewItem(new[]{"#"+msg.id,msg.inbound?"收件":"发件",msg.replyTo>0?"#"+msg.replyTo:"—",msg.Label,
                        When(msg.time),msg.taken>0?When(msg.taken):"—"}){Tag=msg};
                    list.Items.Add(item);
                    if(previous!=null&&previous.id==msg.id)item.Selected=true;
                    if(first!=null&&((Mail)first.Tag).id==msg.id)keep=item;
                }
                if(keep!=null)list.TopItem=keep;
                else if(list.SelectedItems.Count==1)list.SelectedItems[0].EnsureVisible();
                var active=selected();
                if(shown!=0&&(active==null||active.id!=shown||!active.Pending))hide();
            }finally{list.EndUpdate();rendering=false;}
        };
        list.SelectedIndexChanged+=(o,e)=>{if(!rendering){hide();enable();}};
        // Selecting a row never fetches its body. Let a user keep the original
        // in sight while drafting, until the required outbound preview.
        Action changed=()=>{
            requestId=null;
            if(shown==0||shown!=replyTo)hide();
            enable();
        };
        draft.TextChanged+=(o,e)=>changed();
        Action<long> locate=id=>{
            if(ended()){expire();return;}
            hide();
            var match=records.FirstOrDefault(m=>m.id==id);
            if(match==null)return;
            if(thread!=0&&thread!=match.thread){thread=0;render();}
            var item=list.Items.Cast<ListViewItem>().FirstOrDefault(i=>((Mail)i.Tag).id==id);
            if(item==null)return;
            item.Selected=true;item.Focused=true;item.EnsureVisible();list.Focus();
            status.Text="已定位 #"+id+(match.Pending?"。点“查看正文”查看。":"。只保留回执。");
            enable();
        };
        original.Click+=(o,e)=>{var msg=selected();if(msg!=null)locate(msg.replyTo);};
        firstMail.Click+=(o,e)=>{var msg=oldest();if(msg!=null)locate(msg.id);};
        group.Click+=(o,e)=>{
            if(ended()){expire();return;}
            var msg=selected();
            thread=thread>0||msg==null?0:msg.thread;
            hide();render();enable();
            status.Text=thread==0?"已显示全部收发记录。":"当前组 #"+thread+"   ·   "+list.Items.Count+" 条记录，按编号排列。";
        };
        reply.Click+=(o,e)=>{
            if(ended()){expire();return;}
            var msg=selected();
            if(replyTo>0)replyTo=0;
            else if(msg!=null&&msg.CanReply)replyTo=msg.id;
            else return;
            changed();
            status.Text=replyTo==0?"已取消关联，草稿保留。":"已关联收件 #"+replyTo+"。切换选中项不会改变回复目标。";
            draft.Focus();
        };
        review.Click+=(o,e)=>{
            if(ended()){expire();return;}
            hide();reviewed=draft.Text;
            if(requestId==null)requestId=Guid.NewGuid().ToString("N");
            preview.Text=reviewed;
            detail.Text="将投递到 "+row.name+(replyTo>0?"    ·    回复 #"+replyTo:"");
            status.Text="请核对左侧全文。确认投递后，对端即可取件。";
            enable();
        };
        Func<string,Task> act=async action=>{
            if(busy||expired)return;
            if(ended()){expire();return;}
            var msg=selected();
            if(action=="preview"||action=="receive"||action=="withdraw"){
                if(msg==null||!msg.Pending)return;
                if(action=="receive"&&(msg!=oldest()||msg.id!=shown))return;
                if(action=="withdraw"&&(msg.inbound||msg.state!="waiting"))return;
            }
            if(action=="post"&&(!post.Enabled||reviewed==null||reviewed!=draft.Text||requestId==null))return;
            bool quiet=action=="sync";
            syncing=quiet;busy=true;enable();
            try{
                if(action=="post"&&!confirm(f,"将左侧已核对的正文加入本地发件箱？\n"+row.Identity+
                    (replyTo>0?"\n回复收件 #"+replyTo+"，不会附带原文或确认收件。":"\n新发件，未关联任何收件。")+
                    "\n确认后对端即可取件。已取出的消息无法撤回。"))return;
                if(action=="withdraw"&&!confirm(f,"撤回尚未取出的发件 #"+msg.id+"？\n"+row.Identity))return;
                if(action=="receive"&&!confirm(f,"确认收件 #"+msg.id+" 并清除正文？\n"+row.Identity))return;
                if(expired||ended()){expire();return;}
                var identityRequest=new{op="history",row.id,row.name,row.scope,row.revision};
                Data result=null;
                if(!quiet&&action!="history"){
                    object req;
                    if(action!="post")req=new{op=action,row.id,row.name,row.scope,row.revision,message=msg.id,msg.inbound};
                    else if(replyTo>0)req=new{op=action,row.id,row.name,row.scope,row.revision,text=reviewed,requestId=requestId,replyTo=replyTo};
                    else req=new{op=action,row.id,row.name,row.scope,row.revision,text=reviewed,requestId=requestId};
                    result=await Task.Run(()=>Admin(req));
                    if(action=="post"){replyTo=0;draft.Clear();}
                }
                var data=await Task.Run(()=>Admin(identityRequest));
                if(f.IsDisposed)return;
                if(expired||ended()){expire();return;}
                live=true;
                records=data.items;
                render();
                if(replyTo>0&&replyTarget()==null)hide();
                if(action=="preview"){
                    var stillVisible=selected();
                    hide();
                    if(stillVisible!=null&&stillVisible.Pending&&stillVisible.id==msg.id){
                        preview.Text=result.text.Replace("\r\n","\n").Replace('\r','\n').Replace("\n","\r\n");
                        shown=msg.id;
                        detail.Text=(msg.inbound?"收件":"发件")+" #"+msg.id;
                        status.Text=!msg.inbound?"正在查看本地发件，不会替对端确认。":
                            oldest()!=null&&oldest().id!=msg.id?"请先确认最早的收件 #"+oldest().id+"，可在全部收发中查看。":"正文已取出。请按顺序确认收件。";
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
                hide();records=new Mail[0];list.Items.Clear();live=false;
                status.Text="请刷新核对。"+ex.Message;
            }finally{
                syncing=false;busy=false;
                if(!f.IsDisposed)enable();
            }
        };
        foreach(var b in new[]{word,tasks})b.Click+=async(o,e)=>{
            if(busy||expired||!b.Enabled)return;
            if(ended()){expire();return;}
            var msg=selected();
            if(msg==null||msg.id!=shown||!msg.inbound||msg.state!="taken")return;
            busy=true;enable();
            try{
                using(var window=MailCopy(row,msg.id,b==tasks,confirm))window.ShowDialog(f);
            }finally{busy=false;enable();}
            await act("history");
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
