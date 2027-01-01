// Only inspect dialogs created inside this synthetic test process.
using System;
using System.Drawing;
using System.Linq;
using System.IO;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

class MailCopyFixture {
    static void Require(bool ok,string label){if(!ok)throw new Exception(label);}
    static async Task Until(Func<bool> check,string label){
        for(int i=0;i<230;i++){
            if(check())return;
            await Task.Delay(35);
        }
        throw new TimeoutException(label);
    }
    static Button Btn(Form f,string name){return f.Controls.OfType<Button>().Single(x=>x.Text==name);}
    static void Click(Form f,string name){
        var b=Btn(f,name);
        Require(b.Enabled,"unexpected disabled button "+name);
        b.PerformClick();
    }
    static bool revoked;
    static int prompts;
    static bool accept;
    static async Task Handle(Form parent,bool tasks,string picture){
        Form window=null;
        try{
            await Until(()=>{
                window=Application.OpenForms.Cast<Form>().FirstOrDefault(x=>x.Owner==parent);
                return window!=null&&Btn(window,"关闭").Enabled;
            },"missing child");
            var status=window.Controls.OfType<TextBox>().Single(x=>x.AccessibleName=="另存结果");
            string button=tasks?"生成表格":"生成文档";
            var detail=window.Controls.OfType<TextBox>().Single(x=>x.AccessibleName=="另存内容");
            if(tasks){
                var list=window.Controls.OfType<CheckedListBox>().Single();
                Require(list.Items.Count==3&&list.CheckedItems.Count==0&&!Btn(window,button).Enabled,"tasks unavailable "+status.Text);
                Click(window,"全选");
                Require(list.CheckedItems.Count==3,"select all");
                Click(window,"清空");
                Require(list.CheckedItems.Count==0&&!Btn(window,button).Enabled,"select none");
                list.SetItemChecked(0,true);
                list.SetItemChecked(2,true);
                list.SelectedIndex=2;
                Require(detail.Text=="=1+2","literal preview");
                if(revoked){
                    Console.WriteLine("READY_FOR_REVOCATION");
                    await Until(()=>!Btn(window,button).Enabled&&detail.Text==""&&list.Items.Count==0,"sensitive preview retained");
                    Require(status.Text.Contains("失效")&&prompts==0,"revoke did not invalidate preview");
                    return;
                }
                using(var bmp=new Bitmap(window.Width,window.Height)){
                    window.DrawToBitmap(bmp,new Rectangle(Point.Empty,bmp.Size));
                    bmp.Save(picture,System.Drawing.Imaging.ImageFormat.Png);
                }
            }else Require(detail.Text.Contains("/tools")&&detail.Text.Contains("SYNTH_PRIVATE"),"raw preview");
            accept=false;
            Click(window,button);
            Require(status.Text.Contains("未保存")&&Btn(window,button).Enabled,"decline");
            accept=true;
            Click(window,button);
            await Until(()=>Btn(window,"关闭").Enabled,"write timeout");
            Require(status.Text.Contains(tasks?".xlsx":".docx")&&status.Text.Contains("未确认收件")&&
                detail.Text==""&&!Btn(window,button).Enabled,"failed output "+status.Text);
        }finally{
            if(window!=null)window.Close();
        }
    }
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var type=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        var flags=BindingFlags.NonPublic|BindingFlags.Static;
        var pairing=type.GetNestedType("Pairing",BindingFlags.NonPublic);
        var row=Activator.CreateInstance(pairing);
        Action<string,object> set=(k,v)=>pairing.GetProperty(k).SetValue(row,v,null);
        set("id",Int64.Parse(args[1]));set("expires",Int64.Parse(args[2]));
        set("scope","whale/fixture");set("name","ui-test");set("mode","in");
        Func<Form,string,bool> confirm=(form,msg)=>{
            Require(msg.Contains("whale/fixture")&&msg.Contains("ui-test")&&msg.Contains("#"+args[3]),"unscoped");
            if(msg.Contains("Excel"))Require(msg.Contains("1,3"),"selection missing");
            prompts++;return accept;
        };
        if(args.Length>6)set("revision",Int64.Parse(args[6]));
        revoked=args.Length>=6&&args[5]=="revoke";
        int result=1;
        using(var f=(Form)type.GetMethod("Mailbox",flags).Invoke(null,new object[]{row,confirm})){
            f.ShowInTaskbar=false;f.Opacity=0;
            f.Shown+=async(o,e)=>{
                try{
                    Func<bool> idle=()=>Btn(f,"刷新记录").Enabled;
                    await Until(idle,"load");
                    Click(f,"最早收件");
                    Require(!Btn(f,"另存文档").Enabled&&!Btn(f,"挑选待办").Enabled,"premature");
                    Click(f,"查看正文");
                    await Until(()=>idle()&&Btn(f,"挑选待办").Enabled,"no body");
                    foreach(var tasks in new[]{true,false}){
                        var job=Handle(f,tasks,args[4]);
                        Click(f,tasks?"挑选待办":"另存文档");
                        await job;
                        if(revoked){
                            await Until(()=>idle()&&!Btn(f,"确认收件").Enabled&&!Btn(f,"另存文档").Enabled,
                                "parent remained authorized");
                            result=0;
                            Console.WriteLine("PASS revocation during desktop selection hides preview and disables save");
                            return;
                        }
                        await Until(()=>idle()&&Btn(f,"确认收件").Enabled,"lost message");
                    }
                    Require(prompts==4,"number of confirmations");
                    Console.WriteLine("PASS standalone mailbox, unchecked defaults, selected items, cancel, document and no automatic receipt");
                    result=0;
                }catch(Exception ex){Console.Error.WriteLine(ex);}
                finally{f.Dispose();Application.ExitThread();}
            };
            Application.Run(f);
        }
        return result;
    }
}
