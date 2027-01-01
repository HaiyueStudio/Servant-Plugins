// The only capture target is the synthetic form created by this program.
// Exercise the actual packaged Office and Window applications.
using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Text;

class GuideFixture : Form {
    const BindingFlags Flags=BindingFlags.NonPublic|BindingFlags.Static;
    protected override bool ShowWithoutActivation {get{return true;}}
    static void Require(bool condition,string why){if(!condition)throw new Exception(why);}
    static object InvokeApp(Type app,string method,params object[] args){
        return app.GetMethod(method,Flags).Invoke(null,args);
    }
    static void CaptureSample(Type app,bool movie){
        using(var form=new GuideFixture{Text="Servant isolated guide",FormBorderStyle=FormBorderStyle.None,
                ShowInTaskbar=false,Opacity=.02,BackColor=Color.White,ClientSize=new Size(640,280)}){
            form.Controls.Add(new Label{Text="工作台",Left=26,Top=28,AutoSize=true,Font=new Font("Microsoft YaHei UI",18)});
            form.Controls.Add(new Label{Text="SYNTH_SECRET",Left=36,Top=112,AutoSize=true});
            var step=new Label{Left=220,Top=81,Width=380,Height=146,TextAlign=ContentAlignment.MiddleCenter,
                ForeColor=Color.White,BackColor=Color.Teal,Font=new Font("Microsoft YaHei UI",16)};
            form.Controls.Add(step);
            int tick=0;
            var animation=new Timer{Interval=85};
            animation.Tick+=(o,e)=>{
                tick++;
                step.BackColor=Color.FromArgb(30+tick*23%175,75+tick*9%145,145+tick*11%90);
                step.Text="验收步骤   "+tick;
                form.Refresh();
            };
            if(movie)animation.Start();
            System.Threading.EventWaitHandle stop=null;
            form.Shown+=async(o,e)=>{
                try{
                    int i=0;
                    while(true){
                        var scope=await Task.Run(()=>Console.ReadLine());
                        if(scope==null)break;
                        bool longest=movie&&scope.StartsWith("long:");
                        if(longest)scope=scope.Substring(5);
                        i++;
                        step.BackColor=i%2==1?Color.Teal:Color.SteelBlue;
                        step.Text=i%2==1?"选择文件":"核对内容";
                        form.Refresh();
                        var ticket=InvokeApp(app,"Target",form.Handle);
                        var kind=ticket.GetType();
                        var layout=(int[])InvokeApp(app,"FrameLayout",form.Handle);
                        kind.GetField("Layout").SetValue(ticket,layout);
                        kind.GetField("Area").SetValue(ticket,new int[]{layout[0],layout[1],0,0,layout[0],layout[1]});
                        kind.GetField("Masks").SetValue(ticket,new int[]{10,85,190,97});
                        var issue=app.GetMethods(Flags).Single(m=>m.Name=="Issue"&&m.GetParameters().Length==4);
                        string code=(string)issue.Invoke(null,new object[]{ticket,movie?"record":"capture",movie?(longest?"30,15":"2,8"):"",scope});
                        if(movie&&scope=="desktop"){
                            stop=new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.ManualReset,
                                (string)InvokeApp(app,"EventName",code));
                        }
                        Console.WriteLine(code);
                    }
                }catch(Exception ex){Console.Error.WriteLine(ex);Environment.ExitCode=1;}
                finally{form.Close();}
            };
            Application.Run(form);
            animation.Dispose();
            if(stop!=null)stop.Dispose();
        }
    }
    static void Expire(Type app){
        string owner=Console.ReadLine(),code=Console.ReadLine();
        var type=app.GetNestedType("Guide",BindingFlags.NonPublic);
        var ticket=app.GetMethod("RedeemOnce",Flags).MakeGenericMethod(type).Invoke(null,new object[]{code,owner,false});
        foreach(var step in (Array)type.GetField("Steps").GetValue(ticket))
            step.GetType().GetField("Expires").SetValue(step,DateTime.UtcNow.AddSeconds(-1).Ticks);
        Console.WriteLine(app.GetMethod("IssueScoped",Flags).MakeGenericMethod(type).Invoke(null,new object[]{ticket,owner}));
    }
    static void Editor(Type app,string mode,string image){
        int prompts=0;
        Func<Form,string,bool> confirm=(owner,summary)=>{
            prompts++;
            Require(summary.Contains("操作说明")&&summary.Contains("步骤")&&summary.Contains("嵌入 Word"),"invalid review");
            return mode!="cancel";
        };
        using(var form=(Form)InvokeApp(app,"GuideForm",confirm)){
            form.Opacity=0;form.ShowInTaskbar=false;form.Show();Application.DoEvents();
            Func<string,Button> button=s=>form.Controls.OfType<Button>().Single(b=>b.Text==s);
            Action<string> click=s=>{Require(button(s).Enabled,"Disabled "+s);button(s).PerformClick();Application.DoEvents();};
            Func<string,TextBox> text=s=>form.Controls.OfType<TextBox>().Single(b=>b.AccessibleName==s);
            var box=text("图文说明结果");
            var caption=text("步骤说明");
            var list=form.Controls.OfType<ListBox>().Single();
            var preview=form.Controls.OfType<PictureBox>().Single();
            var desktop=form.Controls.OfType<ComboBox>().Single();
            Require(!button("生成文档").Enabled&&!button("授权给桌宠").Enabled,"premature generation");
            text("说明标题").Text="操作说明 & 本地验收";
            string line;
            int count=0;
            while((line=Console.ReadLine())!=null){
                if(mode=="desktop"){
                    desktop.SelectedIndex=Int32.Parse(line);
                    click("添加桌面截图");
                }else{
                    text("截图交接码").Text=line;
                    click("接收截图");
                    Require(text("截图交接码").Text=="","code retained");
                }
                if(list.Items.Count==count){
                    Require(mode=="reject"&&prompts==0,"unexpected intake denial "+box.Text);
                    Console.WriteLine(box.Text);return;
                }
                count++;
                Require(preview.Image!=null&&list.Items.Count==count,"preview missing");
                Require(!button("生成文档").Enabled&&!button("授权给桌宠").Enabled,"blank caption accepted");
                if(mode=="invalid"){
                    foreach(var bad in new[]{"**粗体**","方向\u202E隐藏","段\u2029落",new String('长',121)}){
                        caption.Text=bad;
                        click("授权给桌宠");
                        Require(prompts==0&&box.Text.Contains("纯文本"),"invalid step accepted");
                    }
                    Console.WriteLine("PASS invalid captions");return;
                }
                if(mode=="full"){
                    caption.Text="步骤 "+count+"    "+new String('图',112);
                    continue;
                }
                caption.Text=count==1?"步骤 A    选择文件":"步骤 B    核对内容";
            }
            Require(count>0&&mode!="reject","unexpected acceptance");
            Require(button("生成文档").Enabled==(mode=="desktop"),"desktop boundary");
            Require(button("授权给桌宠").Enabled==(mode!="desktop"),"profile boundary");
            if(mode=="full"){
                Require(count==6&&!button("接收截图").Enabled&&!button("添加桌面截图").Enabled,"seventh step");
            }else if(count>=2){
                Require(list.SelectedIndex==1,"second step selection");
                click("上移");Require(list.SelectedIndex==0&&caption.Text.Contains("步骤 B"),"move");
                click("下移");click("上移");
                if(mode=="remove"){
                    click("移除"); Require(list.Items.Count==1&&caption.Text.Contains("步骤 A"),"remove");
                }
            }
            if(image.Length>0){
                using(var timer=new Timer{Interval=100}){
                    bool full=false;
                    timer.Tick+=(o,e)=>{
                        timer.Stop();
                        var dialog=Application.OpenForms.Cast<Form>().Single(x=>x.Text.StartsWith("原始截图"));
                        var pixels=dialog.Controls.OfType<Panel>().Single().Controls.OfType<PictureBox>().Single();
                        full=pixels.Size==preview.Image.Size&&pixels.Image.Size==pixels.Size;
                        dialog.Close();
                    };
                    timer.Start();click("查看原图");
                    Require(full,"native-size preview missing");
                }
                using(var bitmap=new Bitmap(form.Width,form.Height)){
                    form.DrawToBitmap(bitmap,new Rectangle(Point.Empty,bitmap.Size));
                    bitmap.Save(image,System.Drawing.Imaging.ImageFormat.Png);
                }
            }
            click(mode=="desktop"?"生成文档":"授权给桌宠");
            Require(prompts==1,"review not called "+box.Text);
            if(mode!="desktop"&&mode!="cancel")Require(preview.Image==null&&list.Items.Count==0,"preview retained");
            string answer=box.Text;
            if(mode=="revoke"){
                click("撤销授权");
                Require(!button("撤销授权").Enabled&&box.Text.Contains("撤销"),"revocation");
            }
            Console.WriteLine(answer);
        }
    }
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Console.OutputEncoding=new UTF8Encoding(false);
        var app=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        if(args[1]=="capture"||args[1]=="movie")CaptureSample(app,args[1]=="movie");
        else if(args[1]=="expire")Expire(app);
        else Editor(app,args[1],args.Length>2?args[2]:"");
        return Environment.ExitCode;
    }
}
