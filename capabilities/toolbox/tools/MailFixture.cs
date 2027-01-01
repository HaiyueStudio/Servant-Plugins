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
        set("name","mail-qa");
        set("mode","both");
        int approvals=0;
        bool agree=false;
        Func<Form,string,bool> confirm=(f,msg)=>{
            Require(msg.Contains("whale/fixture")&&msg.Contains("mail-qa"),"Missing confirmation identity");
            approvals++;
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
                    await Until(()=>idle()&&list.Items.Count==1,"missing queued item");
                    Require(preview.Text==""&&!button("确认收件").Enabled,"Automatic read");
                    list.Items[0].Selected=true;
                    Require(!button("确认收件").Enabled,"Blind ack");
                    button("查看正文").PerformClick();
                    await Until(()=>idle()&&button("确认收件").Enabled,"missing preview, "+status.Text);
                    Require(preview.Text.Contains("synthetic inbound"),"Wrong body");
                    button("确认收件").PerformClick();
                    Require(approvals==1 && preview.Text.Length>0,"Ack not cancellable");
                    agree=true;
                    button("确认收件").PerformClick();
                    await Until(()=>idle()&&preview.Text==""&&status.Text.Contains("已确认"),"ack failed");
                    draft.Text="synthetic draft";
                    Require(!button("确认投递").Enabled,"Confirmation enabled before preview");
                    button("预览发件").PerformClick();
                    Require(preview.Text==draft.Text && button("确认投递").Enabled,"Draft preview missing");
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
                    agree=true;
                    button("确认投递").PerformClick();
                    await Until(()=>idle()&&list.Items.Count==2&&draft.Text=="","Post not queued");
                    var sent=list.Items.Cast<ListViewItem>().Single(i=>i.SubItems[1].Text=="发件");
                    sent.Selected=true;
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
                    Console.WriteLine("PASS independent mailbox UI, no automatic fetch, explicit ack, editable preview, cancel and withdrawal");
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
