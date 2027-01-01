// Only the isolated grant created in pairing.py can be selected here.
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed class MailFixture {
    static void Require(bool ok,string detail){if(!ok)throw new Exception(detail);}
    static async Task Until(Func<bool> ready,string label){
        for(int i=0;i<235;i++){
            if(ready())return;
            await Task.Delay(40);
        }
        throw new TimeoutException(label);
    }
    [STAThread] static int Main(string[] args){
        int result=1;
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var type=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        var flags=BindingFlags.NonPublic|BindingFlags.Static;
        var pairing=type.GetNestedType("Pairing",BindingFlags.NonPublic);
        var row=Activator.CreateInstance(pairing);
        Action<string,object> set=(k,v)=>pairing.GetProperty(k).SetValue(row,v,null);
        set("id",Int64.Parse(args[1]));
        set("expires",Int64.Parse(args[2]));
        set("scope","whale/fixture");
        bool tree=args.Length>=7&&args[3]=="tree";
        string mailbox=tree?"qa-chat":"mail-qa";
        set("name",mailbox);
        set("mode","both");
        int approvals=0;
        bool agree=false;
        string notice="";
        Func<Form,string,bool> confirm=(f,msg)=>{
            Require(msg.Contains("whale/fixture")&&msg.Contains(mailbox),"Missing confirmation identity");
            approvals++;notice=msg;
            return agree;
        };
        using(var dialog=(Form)type.GetMethod("Mailbox",flags).Invoke(null,new object[]{row,confirm})){
            dialog.ShowInTaskbar=false;dialog.Opacity=0;
            dialog.Shown+=async(o,e)=>{
                try {
                    var list=dialog.Controls.OfType<ListView>().Single();
                    var preview=dialog.Controls.OfType<TextBox>().Single(c=>c.ReadOnly);
                    var draft=dialog.Controls.OfType<TextBox>().Single(c=>!c.ReadOnly);
                    var status=dialog.Controls.OfType<Label>().Single(c=>c.AccessibleName=="收发状态");
                    Func<string,Button> button=name=>dialog.Controls.OfType<Button>().Single(x=>x.Text==name);
                    Func<bool> idle=()=>button("刷新记录").Enabled;
                    if(tree){
                        await Until(()=>idle()&&list.Items.Count==5,"Missing branches");
                        var destination=dialog.Controls.OfType<Label>().Single(c=>c.AccessibleName=="草稿目标");
                        Action<string> select=id=>list.Items.Cast<ListViewItem>().Single(i=>i.Text=="#"+id).Selected=true;
                        select(args[4]);
                        button("本组往来").PerformClick();
                        Require(list.Items.Count==4,"Unrelated message in thread");
                        button("定位原件").PerformClick();
                        Require(list.SelectedItems[0].Text=="#"+args[5]&&preview.Text.Length==0,"Failed parent navigation");
                        select(args[4]);
                        button("查看正文").PerformClick();
                        await Until(()=>idle()&&preview.Text=="SYNTH_SIBLING","Missing sibling");
                        Require(!button("确认收件").Enabled,"FIFO skipped");
                        button("关联回复").PerformClick();
                        draft.Text="synthetic response";
                        Require(preview.Text=="SYNTH_SIBLING"&&button("预览发件").Enabled,"Original lost while drafting");
                        button("预览发件").PerformClick();
                        Require(preview.Text==draft.Text&&button("确认投递").Enabled,"Review failed");
                        button("全部收发").PerformClick();
                        select(args[6]);
                        button("本组往来").PerformClick();
                        Require(list.Items.Count==1&&!button("预览发件").Enabled&&!button("确认投递").Enabled,"Cross-thread post");
                        Require(destination.Text.Contains("#"+args[4]),"Reply target changed on selection");
                        button("最早收件").PerformClick();
                        Require(list.Items.Count==5&&list.SelectedItems[0].Text==list.Items[0].Text,"Missing first inbound");
                        Require(!button("确认收件").Enabled&&preview.Text.Length==0&&approvals==0,"Unexpected read or action");
                        button("取消关联").PerformClick();
                        Require(draft.Text=="synthetic response","Lost local draft");
                        result=0;
                        Console.WriteLine("PASS visual thread isolation, pinned reply target, manual navigation, FIFO ack and original preview");
                        return;
                    }
                    await Until(()=>idle()&&list.Items.Count==1,"missing queued item");
                    Require(preview.Text==""&&!button("确认收件").Enabled,"Automatic read");
                    button("最早收件").PerformClick();
                    Require(list.SelectedItems.Count==1&&preview.Text=="","Queue navigation took body");
                    Require(!button("关联回复").Enabled,"Blind reply");
                    Require(!button("确认收件").Enabled,"Blind ack");
                    button("查看正文").PerformClick();
                    await Until(()=>idle()&&button("确认收件").Enabled,"missing preview, "+status.Text);
                    Require(preview.Text.Contains("synthetic inbound"),"Wrong body");
                    button("确认收件").PerformClick();
                    Require(approvals==1 && preview.Text.Length>0,"Ack not cancellable");
                    agree=true;
                    button("确认收件").PerformClick();
                    await Until(()=>idle()&&preview.Text==""&&status.Text.Contains("已确认"),"ack failed");
                    var target=dialog.Controls.OfType<Label>().Single(c=>c.AccessibleName=="草稿目标");
                    string reference=list.SelectedItems[0].Text;
                    button("关联回复").PerformClick();
                    Require(target.Text.Contains(reference),"No reply link to receipt");
                    draft.Text="synthetic draft";
                    Require(!button("确认投递").Enabled,"Confirmation enabled before preview");
                    button("预览发件").PerformClick();
                    Require(preview.Text==draft.Text && button("确认投递").Enabled,"Draft preview missing");
                    button("取消关联").PerformClick();
                    Require(!button("确认投递").Enabled&&preview.Text==""&&draft.Text.Length>0,"Changed target retained approval");
                    button("关联回复").PerformClick();
                    button("预览发件").PerformClick();
                    bool interrupted=false,refreshed=false;
                    button("刷新记录").EnabledChanged+=(sender,change)=>{refreshed=true;};
                    EventHandler onDisable=(sender,change)=>{if(!draft.Enabled)interrupted=true;};
                    draft.EnabledChanged+=onDisable;
                    await Until(()=>refreshed,"No metadata refresh");
                    await Until(idle,"Refresh failed");
                    draft.EnabledChanged-=onDisable;
                    Require(!interrupted&&preview.Text==draft.Text&&button("确认投递").Enabled,"Refresh interrupted draft");
                    draft.Text="synthetic revised draft";
                    Require(!button("确认投递").Enabled&&preview.Text=="","Stale approval survived edit");
                    button("预览发件").PerformClick();
                    agree=false;
                    button("确认投递").PerformClick();
                    Require(approvals==3 && list.Items.Count==1,"Post ignored cancel");
                    Require(notice.Contains("回复收件 "+reference),"Missing target identity in prompt");
                    agree=true;
                    button("确认投递").PerformClick();
                    await Until(()=>idle()&&list.Items.Count==2&&draft.Text=="","Post not queued");
                    var sent=list.Items.Cast<ListViewItem>().Single(i=>i.SubItems[1].Text=="发件");
                    Require(sent.SubItems[2].Text==reference,"Missing reply to receipt");
                    sent.Selected=true;
                    button("本组往来").PerformClick();
                    Require(list.Items.Count==2&&list.Items[0].Text==reference,"Group order mismatch");
                    Require(!button("关联回复").Enabled,"Self reply to outgoing mail");
                    draft.Text="unlinked";
                    Require(!button("预览发件").Enabled,"Accidental unlinked post");
                    draft.Clear();
                    await Until(()=>button("撤回发件").Enabled,"Cannot withdraw unread");
                    button("查看正文").PerformClick();
                    await Until(()=>idle()&&preview.Text=="synthetic revised draft","Missing sender preview");
                    Require(button("撤回发件").Enabled,"Sender preview incorrectly marked as fetched");
                    if(args.Length>3){
                        using(var bitmap=new System.Drawing.Bitmap(dialog.Width,dialog.Height)){
                            dialog.DrawToBitmap(bitmap,new System.Drawing.Rectangle(0,0,dialog.Width,dialog.Height));
                            bitmap.Save(args[3],System.Drawing.Imaging.ImageFormat.Png);
                        }
                    }
                    button("撤回发件").PerformClick();
                    await Until(()=>idle()&&status.Text.Contains("已撤回")&&preview.Text=="","Withdrawal failed");
                    Require(approvals==5 && !button("撤回发件").Enabled,"Withdrawal approval mismatch");
                    button("全部收发").PerformClick();
                    Require(list.Items.Count==2,"Cannot return from conversation view");
                    Console.WriteLine("PASS independent mailbox UI, no automatic fetch, explicit ack, editable preview, explicit reply link, chronological group, cancel and withdrawal");
                    result=0;
                } catch(Exception ex){
                    Console.Error.WriteLine(ex);
                    foreach(var label in dialog.Controls.OfType<Label>().Where(l=>l.AccessibleName=="收发状态"))
                        Console.Error.WriteLine(label.Text);
                } finally{dialog.Dispose();Application.ExitThread();}
            };
            Application.Run(dialog);
        }
        return result;
    }
}
