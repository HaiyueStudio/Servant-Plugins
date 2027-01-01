// The only controls exercised are built in this process from the test archive.
// Intercept both desktop effects so no Explorer window or clipboard is touched.
using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows.Forms;

class OutputFixture {
    const BindingFlags Flags=BindingFlags.NonPublic|BindingFlags.Static;
    static void Require(bool ok,string why){if(!ok)throw new Exception(why);}
    [STAThread] static int Main(string[] args) {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Type app=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        if(args[1]=="bulk"){
            var call=app.GetMethod("Perform",Flags);
            for(int i=0;i<Int32.Parse(args[2]);i++){
                call.Invoke(null,new object[]{"document","SYNTHETIC_MARKER_"+i+"|正文",args[3]});
                Require((string)app.GetField("HistoryWarning",Flags).GetValue(null)=="","indexing failed");
            }
            return 0;
        }
        if(args[1]=="expire"){
            var type=app.GetNestedType("OutputPass",BindingFlags.NonPublic);
            var value=Activator.CreateInstance(type);
            type.GetProperty("Scope").SetValue(value,"whale/fixture",null);
            type.GetProperty("Id").SetValue(value,args[2],null);
            type.GetProperty("Digest").SetValue(value,args[3],null);
            var row=app.GetMethod("FindOutput",Flags).Invoke(null,new object[]{"whale/fixture",args[2]});
            var gate=(string)row.GetType().GetProperty("Gate").GetValue(row,null);
            Require(!String.IsNullOrEmpty(gate),"missing grant generation");
            type.GetProperty("Gate").SetValue(value,gate,null);
            type.GetProperty("Expires").SetValue(value,DateTime.UtcNow.AddSeconds(-1).Ticks,null);
            var method=app.GetMethod("IssueScoped",Flags).MakeGenericMethod(type);
            Console.WriteLine(method.Invoke(null,new object[]{value,"Servant.Output.Pass.v1"}));
            return 0;
        }
        if(args[1]=="redeem"){
            try{
                app.GetMethod("TakeOutput",Flags).Invoke(null,new object[]{Console.ReadLine()});
                Console.Write("ok");
            }catch(TargetInvocationException){Console.Write("denied");}
            return 0;
        }
        int actions=0;
        string expected=Path.GetFullPath(args[2]);
        Action<string,bool> mock=(path,copy)=>{
            Require(expected==path,"unexpected file");
            Require(copy==(actions==0),"unexpected operation");
            actions++;
        };
        using(var f=(Form)app.GetMethod("OutputForm",Flags).Invoke(null,new object[]{mock})){
            f.Show();
            Application.DoEvents();
            var list=f.Controls.OfType<ListView>().Single();
            var code=f.Controls.OfType<TextBox>().Single();
            var kind=f.Controls.OfType<ComboBox>().Single();
            Action<string> click=s=>{f.Controls.OfType<Button>().Single(b=>b.Text==s).PerformClick();Application.DoEvents();};
            Require(list.Items.Count==2&&kind.Enabled,"desktop scope");
            if(args.Length==4){
                using(var bmp=new Bitmap(f.Width,f.Height)){
                    f.DrawToBitmap(bmp,new Rectangle(0,0,bmp.Width,bmp.Height));
                    bmp.Save(args[3]+".desktop.png",System.Drawing.Imaging.ImageFormat.Png);
                }
            }
            kind.SelectedIndex=3;Application.DoEvents();
            Require(list.Items.Count==0,"desktop filter");
            code.Text=Console.ReadLine();
            click("接收桌宠成果");
            Require(!kind.Enabled&&list.Items.Count==1&&list.SelectedItems.Count==1&&actions==0,"one file only");
            Require(code.Text==""&&list.Items[0].SubItems[3].Text==Path.GetFileNameWithoutExtension(expected).Substring(16),"stale selection");
            click("核对文件");
            Require(f.Controls.OfType<Label>().Any(l=>l.Text.Contains("SHA-256")),"no digest");
            if(args.Length==4){
                using(var bmp=new Bitmap(f.Width,f.Height)){
                    f.DrawToBitmap(bmp,new Rectangle(0,0,bmp.Width,bmp.Height));
                    bmp.Save(args[3],System.Drawing.Imaging.ImageFormat.Png);
                }
            }
            click("复制完整路径");click("在文件夹中显示");
            Require(actions==2,"missing effects");
            var plain=File.ReadAllBytes(expected);
            try {
                var tampered=(byte[])plain.Clone();tampered[0]^=1;
                File.WriteAllBytes(expected,tampered);
                click("复制完整路径");click("在文件夹中显示");
                Require(actions==2&&f.Controls.OfType<Label>().Any(l=>l.Text.Contains("未完成操作")),"stale file reused");
            }finally{File.WriteAllBytes(expected,plain);}
            app.GetMethod("OutputOperation",Flags).Invoke(null,new object[]{"revokehandoff",list.Items[0].SubItems[3].Text,"whale/fixture"});
            click("复制完整路径");click("在文件夹中显示");
            Require(actions==2&&f.Controls.OfType<Label>().Any(l=>l.Text.Contains("撤销")),"live permission retained");
            click("刷新桌面成果");
            Require(kind.Enabled&&list.Items.Count==2&&list.SelectedItems.Count==0,"stale grant");
            f.Close();
        }
        return 0;
    }
}
