// Opt-in read-only check of an explicitly provided synthetic Work thread.
using System;
using System.Drawing;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

class WorkFixture {
    static async Task Until(Func<bool> test, Func<string> fail){
        for(int i=0;i<350;i++){
            if(test())return;
            await Task.Delay(80);
        }
        throw new Exception(fail());
    }
    static void Require(bool state,string msg){if(!state)throw new Exception(msg);}
    static Button Button(Form f,string text){return f.Controls.OfType<Button>().Single(b=>b.Text==text);}
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var app=Assembly.LoadFrom(args[0]).GetType("App",true);
        var target=args[2];
        int result=1,prompts=0;
        Func<Form,string,bool> confirm=(f,msg)=>{
            Require(msg.Contains("whale/fixture")&&msg.Contains("live-work")&&msg.Contains(target),"wrong identity");
            prompts++;
            return prompts>1;
        };
        using(var parent=(Form)app.GetMethod("ProjectForm",BindingFlags.NonPublic|BindingFlags.Static).Invoke(null,new object[]{confirm})){
            parent.ShowInTaskbar=false;
            parent.Opacity=0;
            parent.Shown+=async(o,e)=>{
                try{
                    var requests=parent.Controls.OfType<ListView>().Single(w=>w.AccessibleName=="待确认请求");
                    await Until(()=>Button(parent,"刷新").Enabled,()=>"parent not ready");
                    Require(requests.Items.Count==1&&!Button(parent,"接入工作会话").Enabled,"request count");
                    requests.Items[0].Selected=true;
                    Button(parent,"接入工作会话").PerformClick();
                    var f=parent.OwnedForms.Single();
                    f.Opacity=0;f.ShowInTaskbar=false;
                    Func<string,Button> btn=s=>Button(f,s);
                    Func<string,TextBox> box=s=>f.Controls.OfType<TextBox>().Single(b=>b.AccessibleName==s);
                    var choices=f.Controls.OfType<ComboBox>().Single();
                    var latest=f.Controls.OfType<CheckBox>().Single();
                    var status=f.Controls.OfType<Label>().Single(l=>l.AccessibleName=="同步状态");
                    Require(!latest.Checked&&!btn("确认配对").Enabled,"unsafe defaults");
                    box("工作目录").Text=args[1];box("可选会话编号").Text="codex://threads/"+target;
                    btn("查询会话").PerformClick();
                    await Until(()=>choices.Items.Count==1,()=>status.Text);
                    Require(choices.SelectedIndex==-1,"implicit selection");
                    choices.SelectedIndex=0;
                    latest.Checked=true;
                    btn("确认配对").PerformClick();
                    Require(prompts==1&&btn("确认配对").Enabled,"cancel");
                    btn("确认配对").PerformClick();
                    await Until(()=>btn("立即同步").Enabled,()=>status.Text);
                    Require(prompts==2&&!btn("确认发到客户端").Enabled&&!btn("核对待发").Enabled,"wrong permissions");
                    btn("立即同步").PerformClick();
                    await Until(()=>status.Text.Contains("本次收到 1 条"),()=>status.Text);
                    Require(!btn("确认发到客户端").Enabled,"read-only");
                    if(args.Length==4){
                        using(var bmp=new Bitmap(f.Width,f.Height)){
                            f.DrawToBitmap(bmp,new Rectangle(0,0,f.Width,f.Height));
                            bmp.Save(args[3],System.Drawing.Imaging.ImageFormat.Png);
                        }
                    }
                    f.Close();
                    await Until(()=>Button(parent,"刷新").Enabled,()=>"refresh timeout");
                    var grants=parent.Controls.OfType<ListView>().Single(w=>w.AccessibleName=="生效中的授权");
                    grants.Items[0].Selected=true;
                    Require(Button(parent,"连接工作会话").Enabled&&!Button(parent,"连接诊断").Enabled,"wrong route");
                    result=0;
                }catch(Exception x){Console.Error.WriteLine(x.Message);}
                finally{parent.Close();Application.ExitThread();}
            };
            Application.Run(parent);
        }
        return result;
    }
}
