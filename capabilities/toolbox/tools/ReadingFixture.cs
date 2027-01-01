// Isolated, noninteractive tests. All inputs/outputs live under a temporary fixture directory.
using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed class ReadingFixture {
    const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
    const BindingFlags Instance=BindingFlags.Instance|BindingFlags.NonPublic;
    static int result=1;
    static Type app;
    static void Require(bool ok,string error){if(!ok)throw new Exception(error);}
    static async Task WaitFor(Func<bool> condition,string message){
        for(int i=0;i<200;i++){if(condition())return;await Task.Delay(25);}
        throw new TimeoutException(message);
    }
    static void Issue(string[] args){
        var source=app.GetMethod("LoadReading",Flags).Invoke(null,new object[]{args[2],null});
        var query=source.GetType().GetMethod("Plan",Instance).Invoke(source,new object[]{
            args[3],args[4],int.Parse(args[5]),int.Parse(args[6]),int.Parse(args[7])});
        query.GetType().GetField("Filter").SetValue(query,int.Parse(args[9]));
        bool chart=args[1]=="columnchart"||args[1]=="linechart"||args[1]=="swapped"||args[1]=="statschart";
        if(chart)query.GetType().GetField("Chart").SetValue(query,args[1]=="columnchart"?"columnchart":"linechart");
        if(args[1]=="statschart"||args[1]=="stats")query.GetType().GetField("Statistics").SetValue(query,true);
        source.GetType().GetMethod("Select",Instance).Invoke(source,new object[]{query});
        if(args[1]=="mismatch")query.GetType().GetField("PreviewHash").SetValue(query,"old");
        if(args[1]=="expire")query.GetType().GetField("Until").SetValue(query,0L);
        if(args[1]=="swapped")query.GetType().GetField("Chart").SetValue(query,"columnchart");
        if(args[1]=="export"||chart){
            var export=Activator.CreateInstance(app.GetNestedType("Extraction",BindingFlags.NonPublic));
            export.GetType().GetField("Query").SetValue(export,query);
            query=export;
        }
        var issue=app.GetMethod("IssueScoped",Flags).MakeGenericMethod(query.GetType());
        Console.WriteLine(issue.Invoke(null,new object[]{query,args[8]}));
    }
    [STAThread] static int Main(string[] args){
        app=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        if(args[1]!="ui"){
            try{Issue(args);return 0;}
            catch(TargetInvocationException ex){Console.Error.WriteLine(ex.InnerException.Message);return 2;}
        }
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        int approved=0;
        string lastRequest="";
        string file=args[2];
        bool agree=false;
        Func<Form,string> picker=f=>file;
        Func<Form,string,bool> consent=(f,text)=>{
            Require(text.Contains("whale/fixture")&&text.Contains(Path.GetFileName(file)),"approval missing identity");
            lastRequest=text;approved++;
            return agree;
        };
        using(var f=(Form)app.GetMethod("ReadingForm",Flags).Invoke(null,new object[]{picker,consent})){
            f.Opacity=0;f.ShowInTaskbar=false;
            f.Shown+=async(o,e)=>{
                var buttons=f.Controls.OfType<Button>();
                Func<string,Button> button=n=>buttons.Single(b=>b.Text==n);
                Func<string,TextBox> box=n=>f.Controls.OfType<TextBox>().Single(b=>b.AccessibleName==n);
                Func<string,ComboBox> choice=n=>f.Controls.OfType<ComboBox>().Single(b=>b.AccessibleName==n);
                var grid=f.Controls.OfType<DataGridView>().Single();
                var status=box("操作结果");
                var preview=box("桌宠摘要");
                try{
                    Require(!button("授权读取").Enabled&&!button("本地导出").Enabled,"empty controls");
                    button("选择文件").PerformClick();
                    await WaitFor(()=>button("选择文件").Enabled,"open workbook");
                    Require(choice("工作表").Items.Count==2,"wrong visible sheets");
                    choice("工作表").SelectedItem="订单";
                    choice("查找列").SelectedIndex=2;
                    box("关键字").Text="已交";
                    choice("分组列").SelectedIndex=1;
                    choice("合计列").SelectedIndex=3;
                    button("预览结果").PerformClick();
                    Require(preview.Text.Contains("合计 27.75")&&grid.Rows.Count==2&&grid.Columns.Count==4,"wrong group sum");
                    Require(!button("授权读取").Enabled&&!button("授权导出").Enabled,"scope missing");
                    box("限定桌宠范围").Text="whale/fixture";
                    if(args.Length>4){
                        using(var image=new Bitmap(f.Width,f.Height)){
                            f.DrawToBitmap(image,new Rectangle(0,0,f.Width,f.Height));
                            image.Save(args[4],System.Drawing.Imaging.ImageFormat.Png);
                        }
                    }
                    var stats=f.Controls.OfType<CheckBox>().Single();
                    choice("结果格式").SelectedIndex=1;
                    Require(preview.Text==""&&!button("授权导出").Enabled,"stale format");
                    button("预览结果").PerformClick();
                    Require(grid.Columns.Count==2&&grid.Rows.Count==2&&button("查看图表").Enabled,"missing grouped chart");
                    bool seen=false;
                    f.BeginInvoke(new Action(()=>{
                        var dialog=f.OwnedForms.Single();
                        try{
                            var plot=dialog.Controls.Cast<Control>().Single();
                            seen=plot.Visible&&plot.AccessibleName=="图表预览"&&plot.AccessibleDescription.Contains("柱状图");
                            if(args.Length>4){
                                using(var image=new Bitmap(dialog.Width,dialog.Height)){
                                    dialog.DrawToBitmap(image,new Rectangle(0,0,dialog.Width,dialog.Height));
                                    image.Save(Path.Combine(Path.GetDirectoryName(args[4]),"reading-chart.png"),System.Drawing.Imaging.ImageFormat.Png);
                                }
                            }
                        }finally{dialog.Close();}
                    }));
                    button("查看图表").PerformClick();
                    Require(seen,"chart dialog missing");
                    button("授权导出").PerformClick();
                    Require(lastRequest.Contains("柱状图")&&lastRequest.Contains("合计值")&&
                        !lastRequest.Contains("小鲸")&&!status.Text.Contains("/tools"),"unexpected chart disclosure or ignored cancel");
                    button("本地导出").PerformClick();
                    await WaitFor(()=>button("选择文件").Enabled,"export grouped chart");
                    Require(status.Text.Contains("已生成"),"missing chart export");
                    stats.Checked=true;
                    Require(!choice("结果格式").Enabled&&!button("查看图表").Enabled&&choice("结果格式").SelectedIndex==0,"stale chart after stats");
                    Require(!button("授权读取").Enabled,"statistics choice did not clear consent");
                    button("预览结果").PerformClick();
                    Require(!preview.Text.Contains("小鲸")&&!preview.Text.Contains("订单")&&preview.Text.Contains("27.75")&&
                        !button("授权导出").Enabled&&button("授权读取").Enabled,"statistics leaked content");
                    stats.Checked=false;button("预览结果").PerformClick();
                    button("授权导出").PerformClick();
                    Require(approved==2&&!status.Text.Contains("/tools"),"ignored cancel");
                    agree=true;
                    button("授权读取").PerformClick();
                    Require(status.Text.StartsWith("/tools 读取摘要 "),"missing read ticket");
                    string read=status.Text;
                    button("撤销授权").PerformClick();
                    Require(status.Text.Contains("已撤销"),"revoke failed");
                    button("本地导出").PerformClick();
                    await WaitFor(()=>button("选择文件").Enabled,"export workbook");
                    Require(status.Text.Contains("已导出 2 行"),"missing export");
                    button("授权导出").PerformClick();
                    Require(status.Text.StartsWith("/tools 导出筛选 "),"missing export ticket");
                    string export=status.Text;
                    choice("条件").SelectedIndex=2;
                    Require(preview.Text==""&&!button("授权导出").Enabled,"stale filter");
                    choice("查找列").SelectedIndex=3;
                    box("关键字").Text="10..20";button("预览结果").PerformClick();
                    Require(preview.Text.Contains("合计 29.0")&&grid.Rows.Count==2,"UI range mismatch");
                    choice("工作表").SelectedItem="备注";
                    Require(preview.Text==""&&!button("授权读取").Enabled&&!button("本地导出").Enabled,"stale output after page change");
                    file=args[3];
                    button("选择文件").PerformClick();
                    await WaitFor(()=>button("选择文件").Enabled,"open document");
                    Require(!choice("分组列").Enabled,"wrong mode");
                    box("关键字").Text="签收";
                    button("预览结果").PerformClick();
                    Require(preview.Text.Contains("需要签收")&&!preview.Text.Contains("忽略")&&!button("授权导出").Enabled,"word result");
                    box("关键字").Text="新";
                    Require(!button("授权读取").Enabled&&preview.Text=="","stale keyword");
                    Require(approved==4,"consent missing");
                    Console.WriteLine(read);Console.WriteLine(export);
                    result=0;
                }catch(Exception ex){
                    Console.Error.WriteLine(ex);
                    foreach(var label in f.Controls.OfType<Label>())Console.Error.WriteLine(label.Text);
                    Console.Error.WriteLine(status.Text);Console.Error.WriteLine(preview.Text);
                }finally{f.Dispose();Application.ExitThread();}
            };
            Application.Run(f);
        }
        return result;
    }
}
