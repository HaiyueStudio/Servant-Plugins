// Built from test sources; only the isolated QA host and its own dialogs are used.
using System;
using System.Drawing;
using System.Linq;
using System.Reflection;
using System.Windows.Forms;
using System.Threading.Tasks;
using System.IO;

class PauseFixture {
    static async Task Wait(Func<bool> test){
        for(int i=0;i<120;i++){
            if(test())return;
            await Task.Delay(55);
        }
        throw new TimeoutException("Project center did not settle");
    }
    static void Require(bool test,string message){
        if(!test)throw new Exception(message);
    }
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var app=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        bool paused=args[1]=="resume", accept=args[1]!="cancel";
        int confirmations=0,exit=1;
        Func<Form,string,bool> confirm=(dialog,message)=>{
            Require(message.Contains("whale/fixture")&&message.Contains("studio")&&message.Contains("双向")&&message.Contains("有效至"),"bad identity");
            Require(message.Contains(paused?"恢复收发":"暂停收发"),"bad action");
            confirmations++;
            return accept;
        };
        using(var panel=(Form)app.GetMethod("ProjectForm",BindingFlags.NonPublic|BindingFlags.Static).Invoke(null,new object[]{confirm})){
            panel.Opacity=0;panel.ShowInTaskbar=false;
            panel.Shown+=async(o,e)=>{
                try{
                    Func<string,Button> button=s=>panel.Controls.OfType<Button>().Single(b=>b.Text==s);
                    var list=panel.Controls.OfType<ListView>().Single(l=>l.AccessibleName=="生效中的授权");
                    var output=panel.Controls.OfType<TextBox>().Single(c=>c.ReadOnly);
                    var toggle=panel.Controls.OfType<Button>().Single(b=>b.AccessibleName=="暂停或恢复配对授权");
                    await Wait(()=>button("刷新").Enabled);
                    Require(!toggle.Enabled,"selected by default");
                    Func<ListViewItem> target=()=>list.Items.Cast<ListViewItem>().Single(i=>i.Text=="whale/fixture"&&i.SubItems[1].Text=="studio");
                    Action<bool> verify=state=>{
                        Require(toggle.Text==(state?"恢复收发":"暂停收发")&&toggle.Enabled,"wrong button");
                        Require((target().SubItems[4].Text=="已暂停")==state,"state column");
                        Require(button("撤销并清空").Enabled,"no revoke");
                        foreach(var label in new[]{"后台监听指令","连接诊断","项目收发","查看连接配置"})
                            Require(button(label).Enabled!=state,"wrong button state: "+label);
                    };
                    target().Selected=true;
                    await Wait(()=>toggle.Enabled);
                    verify(paused);
                    if(args[1]=="external"){
                        button("查看连接配置").PerformClick();
                        await Wait(()=>button("刷新").Enabled&&output.Text.Contains("--project-profile"));
                        Console.WriteLine("PREVIEW_READY");
                        await Wait(()=>output.Text==""&&!toggle.Enabled);
                        Require(list.SelectedItems.Count==0&&!button("查看连接配置").Enabled&&confirmations==0,"stale selection");
                        exit=0;return;
                    }
                    if(!paused){
                        button("后台监听指令").PerformClick();
                        Require(output.Text=="/tools 后台监听 studio","expected pending preview");
                    }
                    toggle.PerformClick();
                    await Wait(()=>button("刷新").Enabled);
                    Require(confirmations==1,"explicit confirmation missing");
                    if(accept){
                        Require(output.Text==""&&!toggle.Enabled,"leaked previous selection");
                        target().Selected=true;
                        await Wait(()=>toggle.Enabled);
                        verify(!paused);
                        if(args.Length>2){
                            using(var bitmap=new Bitmap(panel.Width,panel.Height)){
                                panel.DrawToBitmap(bitmap,new Rectangle(0,0,bitmap.Width,bitmap.Height));
                                bitmap.Save(args[2],System.Drawing.Imaging.ImageFormat.Png);
                            }
                        }
                    }else verify(paused);
                    exit=0;
                }catch(Exception error){Console.Error.WriteLine(error);}
                finally{panel.Close();}
            };
            Application.Run(panel);
        }
        return exit;
    }
}
