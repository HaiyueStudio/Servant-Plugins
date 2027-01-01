using System;
using System.Drawing;
using System.Linq;
using System.IO;
using System.Reflection;
using System.Diagnostics;
using System.Windows.Forms;
using System.Text;

class FrameFixture {
    const BindingFlags Flags=BindingFlags.NonPublic|BindingFlags.Static;
    static void Require(bool ok,string reason){if(!ok)throw new Exception(reason);}
    static void Pump(int ms){
        var clock=Stopwatch.StartNew();
        do{Application.DoEvents();System.Threading.Thread.Sleep(8);}while(clock.ElapsedMilliseconds<ms);
    }
    static void Parse(Type app,string folder){
        // Exercise the private container parser separately with mutations of
        // the synthetic clip, independent of the real receipt digest guard.
        var type=app.GetNestedType("RecordedClip",BindingFlags.NonPublic);
        var create=type.GetConstructors(BindingFlags.NonPublic|BindingFlags.Instance).Single();
        var draw=type.GetMethod("Draw",BindingFlags.NonPublic|BindingFlags.Instance);
        int failures=0;
        foreach(var file in Directory.GetFiles(folder,"*.avi")){
            bool good=Path.GetFileName(file)=="valid.avi";
            try{
                using(var stream=File.OpenRead(file))
                using(var clip=(IDisposable)create.Invoke(new object[]{stream,null,null}))
                using(var frame=(Bitmap)draw.Invoke(clip,new object[]{1})){
                    Require(good&&frame.Width==640,"unrejected sample "+file);
                }
            }catch(TargetInvocationException ex){
                if(good||!(ex.InnerException is IOException||ex.InnerException is InvalidDataException))throw;
                failures++;
            }
        }
        Require(failures>=12,"too few samples");
        Console.WriteLine("PASS strict container and JPEG checks, rejected "+failures+" malformed samples");
    }
    static void Expire(Type app){
        string scope=Console.ReadLine(),token=Console.ReadLine();
        var type=app.GetNestedType("FrameGrant",BindingFlags.NonPublic);
        var grant=app.GetMethod("RedeemOnce",Flags).MakeGenericMethod(type).Invoke(null,new object[]{token,scope,false});
        var pass=type.GetProperty("Source").GetValue(grant,null);
        pass.GetType().GetProperty("Expires").SetValue(pass,DateTime.UtcNow.AddSeconds(-1).Ticks,null);
        Console.WriteLine(app.GetMethod("IssueScoped",Flags).MakeGenericMethod(type).Invoke(null,new object[]{grant,scope}));
    }
    static void Test(Type app,string mode,int number,string picture){
        bool desktop=mode=="desktop";
        int clicks=0;
        Func<Form,string,bool> confirm=(owner,message)=>{
            clicks++;
            Require(message.Contains("第 "+number+" / ")&&message.Contains("PNG")&&
                message.Contains(desktop?"桌面录屏":"/fixture"),"wrong confirmation");
            if(mode=="confirmwatch"){
                var view=owner.Controls.OfType<Panel>().Single().Controls.OfType<PictureBox>().Single();
                Console.WriteLine("READY_FOR_REVOCATION");
                var clock=Stopwatch.StartNew();
                while(view.Image!=null&&clock.ElapsedMilliseconds<7000)Pump(40);
                Require(view.Image==null,"modal kept pixels");
            }
            return mode!="cancel";
        };
        using(var f=(Form)app.GetMethod("FrameForm",Flags).Invoke(null,new object[]{confirm})){
            f.Opacity=0;f.ShowInTaskbar=false;f.Show();Application.DoEvents();
            Func<string,Button> button=name=>f.Controls.OfType<Button>().Single(x=>x.Text==name);
            var status=f.Controls.OfType<TextBox>().Single(x=>x.AccessibleName=="选帧结果");
            Action<string> click=name=>{var b=button(name);Require(b.Enabled,name+" disabled "+status.Text);b.PerformClick();};
            var seek=f.Controls.OfType<TrackBar>().Single();
            var view=f.Controls.OfType<Panel>().Single().Controls.OfType<PictureBox>().Single();
            Require(view.Image==null&&!seek.Enabled&&!button("保存为截图").Enabled&&!button("授权给桌宠").Enabled,"autoplay");
            if(desktop)click("打开桌面录屏");
            else{
                var field=f.Controls.OfType<TextBox>().Single(x=>x.AccessibleName=="录屏交接码");
                field.Text=Console.ReadLine();click("接收录屏");
                Require(field.Text.Length==0,"secret retained");
            }
            if(mode=="reject"){
                Require(view.Image==null&&clicks==0&&!seek.Enabled,"unexpected acceptance");
                Console.WriteLine(status.Text);return;
            }
            Require(seek.Enabled&&seek.Value==1&&view.Image.Width==640&&view.Image.Height==280,"failed load "+status.Text);
            Require(button("保存为截图").Enabled==desktop&&button("授权给桌宠").Enabled!=desktop,"desktop boundary");
            if(mode=="watch"){
                Console.WriteLine("READY_FOR_REVOCATION");
                var clock=Stopwatch.StartNew();
                while(view.Image!=null&&clock.ElapsedMilliseconds<7000)Pump(50);
                Require(view.Image==null&&!button("授权给桌宠").Enabled&&!seek.Enabled&&clicks==0,"preview retained");
                Console.WriteLine("PASS live revocation clears preview");return;
            }
            if(picture.Length>0){
                click("播放");
                Require(!button("授权给桌宠").Enabled&&!button("保存为截图").Enabled,"writing while playing");
                Pump(420);
                click("暂停");
                Require(seek.Value>1,"no progress");
                int n=seek.Value;Pump(180);
                Require(seek.Value==n,"pause failed");
                click("上一帧");Require(seek.Value==n-1,"previous");
                click("下一帧");Require(seek.Value==n,"next");
                click("原尺寸");
                Require(view.Size==view.Image.Size,"wrong zoom");
                click("适应窗口");
            }
            if(mode=="limits"){
                Require(seek.Maximum==450,"complete 30s stream");
                for(int i=1;i<=seek.Maximum;i++){
                    seek.Value=i;
                    Require(view.Image!=null&&((Bitmap)view.Image).GetPixel(91,136).R<8,"lost mask on frame "+i);
                }
            }
            seek.Value=number;
            if(picture.Length>0){
                Pump(120);
                using(var bmp=new Bitmap(f.Width,f.Height)){
                    f.DrawToBitmap(bmp,new Rectangle(Point.Empty,bmp.Size));
                    bmp.Save(picture,System.Drawing.Imaging.ImageFormat.Png);
                }
            }
            click(desktop?"保存为截图":"授权给桌宠");
            Require(clicks==1,"confirmation missing");
            string result=status.Text;
            if(mode=="confirmwatch"){
                Require(!button("撤销授权").Enabled&&!result.Contains("/tools")&&!seek.Enabled,"stale approval");
                Console.WriteLine("PASS revocation while confirming clears pixels and denies authorization");
                f.Close();return;
            }
            if(mode!="cancel"&&!desktop){
                Require(view.Image==null&&!seek.Enabled&&button("撤销授权").Enabled,"preview retained");
                if(mode=="revoke"){
                    click("撤销授权");
                    Require(!button("撤销授权").Enabled&&status.Text.Contains("停止"),"revoke failed");
                }
            }
            Console.WriteLine(result);
            f.Close();
        }
    }
    static void Entry(Type app){
        bool reviewed=false;
        Application.Idle+=(o,e)=>{
            if(reviewed||Application.OpenForms.Count==0)return;
            reviewed=true;
            var f=Application.OpenForms.Cast<Form>().Single();
            f.Opacity=0;
            Require(f.Text=="录屏选帧"&&!f.Controls.OfType<TrackBar>().Single().Enabled,"wrong standalone entry");
            var view=f.Controls.OfType<Panel>().Single().Controls.OfType<PictureBox>().Single();
            Require(view.Image==null&&f.Controls.OfType<ComboBox>().Single().Items.Count==1,"unrequested read");
            f.Close();
        };
        int exit=(int)app.GetMethod("Main",Flags).Invoke(null,new object[]{new[]{"--frames"}});
        Require(exit==0&&reviewed,"standalone launch failed");
        Console.WriteLine("PASS dedicated --frames entry, only metadata loaded");
    }
    [STAThread] static int Main(string[] args){
        if(args[1]=="launch"){
            Entry(Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true));
            return 0;
        }
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Console.OutputEncoding=new UTF8Encoding(false);
        var app=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
        if(args[1]=="parse")Parse(app,args[2]);
        else if(args[1]=="expire")Expire(app);
        else Test(app,args[1],Int32.Parse(args[2]),args.Length>3?args[3]:"");
        return 0;
    }
}
