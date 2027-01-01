// Exercise the packaged desktop app against its own in-memory controls, without reading other windows.
using System;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Reflection;
using System.Windows.Forms;

class OfficeFixture {
    static int result=1;
    static void Require(bool ok,string detail){if(!ok)throw new Exception(detail);}
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var type=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        var flags=BindingFlags.NonPublic|BindingFlags.Static;
        if(args.Length==3&&args[1]=="--offer"){
            string mode=args[2];
            var model=type.GetNestedType("ChartOffer",BindingFlags.NonPublic);
            var offer=Activator.CreateInstance(model);
            Action<string,object> set=(name,value)=>model.GetProperty(name).SetValue(offer,value,null);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            set("V",mode=="version"?2:1);
            set("Title","合成草稿");
            set("Chart",mode=="operation"?"document":"linechart");
            set("Body",mode=="formula"?"列,分数;一,1;二,=3":"列,分数;一,1;二,3");
            set("Created",mode=="expired"?now-130:mode=="future"?now+60:now);
            set("Until",mode=="expired"?now-10:mode=="long"?now+3600:now+120);
            var issue=type.GetMethod("IssueScoped",flags).MakeGenericMethod(model);
            Console.WriteLine((string)issue.Invoke(null,new object[]{offer,mode=="unbound"?"":"whale/fixture"}));
            return 0;
        }
        if(args.Length==6){
            try{
                var ticket=type.GetMethod("Review",flags).Invoke(null,new object[]{args[1],args[2],args[3],args[4]});
                if(args[5]=="expire")ticket.GetType().GetField("Until").SetValue(ticket,0L);
                bool scoped=args[5].StartsWith("scope=",StringComparison.Ordinal);
                var issuer=type.GetMethod(scoped?"IssueScoped":"IssueOnce",flags).MakeGenericMethod(ticket.GetType());
                var key=(string)issuer.Invoke(null,scoped?new object[]{ticket,args[5].Substring(6)}:new object[]{ticket});
                if(args[5]=="revoke")type.GetMethod("Revoke",flags).Invoke(null,new object[]{key});
                Console.WriteLine(key);
                return 0;
            }catch(TargetInvocationException ex){
                Console.Error.WriteLine(ex.InnerException.Message);
                return 2;
            }
        }
        using(var edit=(Form)type.GetMethod("RevisionForm",flags).Invoke(null,null)){
            Require(!edit.Controls.OfType<Button>().Single(b=>b.Text=="授权给桌宠").Enabled,"Empty grant enabled");
        }
        var import=type.GetMethod("ReadImport",flags);
        string imported=(string)import.Invoke(null,new object[]{args[1]});
        Require(imported=="工号[文本],城市\n007,杭州\n","UTF-8 import failed");
        try{import.Invoke(null,new object[]{args[2]});throw new Exception("Binary import accepted");}
        catch(TargetInvocationException){}
        using(var form=(Form)type.GetMethod("Desktop",flags).Invoke(null,null)){
            form.ShowInTaskbar=false;
            form.Opacity=0;
            form.Shown+=async(o,e)=>{
                try{
                    var mode=form.Controls.OfType<ComboBox>().Single();
                    var insert=form.Controls.OfType<Button>().Single(b=>b.Text=="填入样例");
                    var save=form.Controls.OfType<Button>().Single(b=>b.Text=="生成新文件");
                    var path=form.Controls.OfType<TextBox>().Single(t=>t.ReadOnly);
                    var grid=form.Controls.OfType<DataGridView>().Single();
                    var paper=form.Controls.OfType<ScrollableControl>().Single(c=>c.AccessibleName=="文档预览");
                    var chart=form.Controls.Cast<Control>().Single(c=>c.AccessibleName=="图表预览");
                    Require(mode.Items.Count==7,"Missing office mode");
                    for(int i=0;i<mode.Items.Count;i++){
                        var body=form.Controls.OfType<TextBox>().Single(t=>t.Multiline);
                        body.Clear();
                        mode.SelectedIndex=i;
                        insert.PerformClick();
                        await Task.Delay(80);
                        if(i<3)Require(paper.Visible&&paper.AccessibleDescription.Contains("Word")&&paper.AutoScrollMinSize.Height>60,"Document preview missing");
                        else if(i<5)Require(grid.Visible&&grid.Rows.Count>=2,"Grid preview missing");
                        else Require(chart.Visible&&!paper.Visible&&!grid.Visible&&chart.AccessibleDescription.Contains("2 个系列"),"Chart preview missing");
                        if(i==4)Require((string)grid.Rows[3].Cells[3].Value=="¥73.80","Incorrect live budget preview");
                        if(args.Length==4&&(i==0||i>=4)){
                            using(var frame=new System.Drawing.Bitmap(form.Width,form.Height)){
                                form.DrawToBitmap(frame,new System.Drawing.Rectangle(0,0,form.Width,form.Height));
                                frame.Save(Path.Combine(args[3],"office-mode-"+i+".png"),System.Drawing.Imaging.ImageFormat.Png);
                            }
                        }
                        path.Clear();
                        save.PerformClick();
                        Require(File.Exists(path.Text),"Save failed "+path.Text);
                        Console.WriteLine(path.Text);
                        if(i>=5){
                            body.Text="类别,值\n一,0\n二,0";
                            await Task.Delay(480);
                            Require(chart.Visible,"Zero values should render");
                            body.Text="类别,值\n一,1\n二,";
                            await Task.Delay(480);
                            Require(!chart.Visible,"Stale preview after error");
                        }
                    }
                    result=0;
                }catch(Exception ex){Console.Error.WriteLine(ex);}
                finally{form.Dispose();Application.ExitThread();}
            };
            Application.Run(form);
        }
        return result;
    }
}
