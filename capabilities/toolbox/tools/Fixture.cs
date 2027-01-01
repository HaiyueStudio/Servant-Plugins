using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Drawing;
using System.Linq;
using System.Threading.Tasks;
internal partial class Fixture {
    [DllImport("user32.dll")]static extern bool ShowWindow(IntPtr h,int cmd);
    // Drive the actual form, replacing its window source with the fixture only.
    static async void ExerciseDesktop(Form fixture,string work){
        string report=Path.Combine(work,"desktop.txt");
        try{
            using(var gui=App.WindowForm(owner=>new[]{App.Target(fixture.Handle)})){
                gui.ShowInTaskbar=false;
                gui.Opacity=0;
                gui.Show(fixture);
                await Task.Delay(150);
                var boxes=gui.Controls.OfType<ComboBox>();
                boxes.Single(b=>b.Items.Count==1).SelectedIndex=0;
                var mode=boxes.Single(b=>b.Items.Count>1);
                Func<string,Button> button=name=>gui.Controls.OfType<Button>().Single(b=>b.Text==name);
                var result=gui.Controls.OfType<TextBox>().Single(b=>b.ReadOnly);
                button("授权给桌宠").PerformClick();
                if(!result.Text.StartsWith("/tools 截图 "))throw new Exception("Consent command missing");
                string ticket=result.Text.Split(' ')[2];
                button("撤销授权").PerformClick();
                if(result.Text!=""||App.Revoke(ticket))throw new Exception("Revoke failed");
                await ExerciseMask(gui,result,work);
                mode.SelectedItem="录屏";
                button("直接执行").PerformClick();
                await Task.Delay(1400);
                if(!button("停止并保存").Enabled)throw new Exception("Inactive stop control "+result.Text);
                button("停止并保存").PerformClick();
                for(int i=0;i<50&&!button("直接执行").Enabled;i++)await Task.Delay(70);
                if(!result.Text.Contains("提前停止")||!result.Text.Contains(".avi"))
                    throw new Exception("Early finish failed "+result.Text);
                if(!result.Text.Contains("2 处固定遮挡"))throw new Exception("Lost recording masks");
                File.WriteAllText(Path.Combine(work,"ui-avi.txt"),result.Text.Substring(result.Text.IndexOf(work,StringComparison.OrdinalIgnoreCase)));
                gui.Close();
                File.WriteAllText(report,"PASS desktop authorize, revoke, mask, undo, cancel, refresh, capture, background record and stop");
            }
        }catch(Exception ex){File.WriteAllText(report,ex.ToString());}
    }
    [STAThread] static void Main(string[] args){
        if(args.Length==1&&args[0]=="--tool"){Environment.Exit(App.Main(args));return;}
        var f=new Form{Text="Servant P08 fixture",Width=488,Height=264,BackColor=Color.AliceBlue,StartPosition=FormStartPosition.CenterScreen};
        var entry=new TextBox{AccessibleName="测试名称",Left=40,Top=50,Width=385};
        var city=new TextBox{AccessibleName="测试城市",Left=40,Top=80,Width=385};
        var secret=new TextBox{AccessibleName="测试口令",UseSystemPasswordChar=true,Left=40,Top=166,Width=385};
        var button=new Button{Text="确认写入",AccessibleName="确认写入",Left=40,Top=110,Width=200,Height=45};
        var label=new Label{Left=325,Top=120,Width=100,Text="0"};
        var left=new TextBox{AccessibleName="重名",Left=40,Top=16,Width=100};
        var right=new TextBox{AccessibleName="重名",Left=160,Top=16,Width=100};
        var lockedField=new TextBox{AccessibleName="只读",Left=280,Top=16,Width=100,ReadOnly=true};
        var covered=new Panel{Left=250,Top=119,Width=30,Height=34,BackColor=Color.Magenta};
        var visible=new Panel{Left=290,Top=119,Width=30,Height=34,BackColor=Color.Magenta};
        f.Controls.AddRange(new Control[]{covered,visible});
        var clock=new Timer{Interval=100};
        clock.Tick+=(o,e)=>{
            label.Text=(Int32.Parse(label.Text)+1).ToString();
            covered.BackColor=visible.BackColor=Int32.Parse(label.Text)%4<2?Color.Magenta:Color.Lime;
            if(File.Exists(Path.Combine(args[0],"resize")))f.Width=524;
            else f.Width=File.Exists(Path.Combine(args[0],"privacy-resize"))?530:488;
            string run=Path.Combine(args[0],"desktop");
            if(File.Exists(run)){
                File.Delete(run);ExerciseDesktop(f,args[0]);
            }
            string freeze=Path.Combine(args[0],"delay");
            if(File.Exists(freeze)){
                File.Delete(freeze);
                File.WriteAllText(Path.Combine(args[0],"busy"),"yes");
                System.Threading.Thread.Sleep(2600);
                File.Delete(Path.Combine(args[0],"busy"));
            }
        };
        button.Click+=(o,e)=>File.WriteAllText(Path.Combine(args[0],"clicked.txt"),entry.Text);
        f.Controls.AddRange(new Control[]{entry,city,button,label,secret,left,right,lockedField});
        entry.TextChanged+=(o,e)=>{
            right.AccessibleName=entry.Text=="触发重名"?"测试城市":"重名";
            File.WriteAllText(Path.Combine(args[0],"first.txt"),entry.Text);
        };
        city.TextChanged+=(o,e)=>{
            if(city.Text=="触发联动")entry.Text="自动改写";
            File.WriteAllText(Path.Combine(args[0],"second.txt"),city.Text);
        };
        f.Shown+=(o,e)=>{
            try{
            ShowWindow(f.Handle,4);
            using(var sample=new Bitmap(80,64)){
                if(!App.IsUniform(sample))throw new Exception("Blank image accepted");
                sample.SetPixel(0,0,Color.White);
                if(App.IsUniform(sample))throw new Exception("Valid image rejected");
            }
            var target=App.Target(f.Handle);
            var expired=target.Copy();
            expired.Until=DateTime.UtcNow.AddSeconds(-1).Ticks;
            try{expired.Check();throw new Exception("Expired consent accepted");}catch(InvalidOperationException){}
            var stale=target.Copy();
            stale.Start++;
            try{App.Issue(stale,"capture","");throw new Exception("PID reuse accepted");}catch(InvalidOperationException){}
            using(var image=App.Preview(target)){
                var scaled=App.Selection(new Size(200,100),new Size(400,200),new Point(120,75),new Point(20,15));
                if(scaled!=new Rectangle(40,30,200,120))throw new Exception("Reverse scaled selection");
                target.Area=App.CropSpec(image.Size,new Rectangle(10,10,212,154));
            }
            MaskTickets(target,args[0]);
            foreach(string entryName in new[]{"bound","wrong","aborted","disconnect","boundedVideo"}){
                bool video=entryName=="boundedVideo"||entryName=="disconnect";
                string code=App.Issue(target,video?"record":entryName=="aborted"?"inspect":"capture",
                    video?"15,10":"","whale/studio");
                File.WriteAllText(Path.Combine(args[0],entryName+".txt"),code);
            }
            foreach(string name in new[]{"crop","cropvideo","cropresize"}){
                var ticket=App.Issue(target,name=="cropvideo"?"record":"capture",name=="cropvideo"?"1,8":"");
                File.WriteAllText(Path.Combine(args[0],name+".txt"),ticket);
            }
            foreach(string mode in new[]{"form","badform","password","duplicate","duplicateName","readonly"}){
                string val=mode=="form"?"测试名称 | 小鲸；测试城市 | 杭州":
                  mode=="password"?"测试名称 | 禁止写入；测试口令 | 禁止写入":
                  mode=="duplicateName"?"测试名称 | 禁止写入；重名 | 禁止写入":
                  mode=="readonly"?"测试名称 | 禁止写入；只读 | 禁止写入":
                  mode=="duplicate"?"测试名称 | 禁止写入；测试名称 | 禁止写入":
                  "测试名称 | 禁止写入；不存在的控件 | 禁止写入";
                File.WriteAllText(Path.Combine(args[0],mode+".txt"),App.Issue(f.Handle,"form",val));
            }
            File.WriteAllText(Path.Combine(args[0],"newDuplicate.txt"),App.Issue(f.Handle,"form","测试名称 | 触发重名；测试城市 | 禁止写入"));
            File.WriteAllText(Path.Combine(args[0],"restoreName.txt"),App.Issue(f.Handle,"fill","测试名称 | 小鲸"));
            File.WriteAllText(Path.Combine(args[0],"rewrite.txt"),App.Issue(f.Handle,"form","测试名称 | 小枫；测试城市 | 触发联动"));
            File.WriteAllText(Path.Combine(args[0],"scopedForm.txt"),App.Issue(target,"form","测试名称 | 小鲸；测试城市 | 杭州","whale/studio"));
            string revoked=App.Issue(f.Handle,"capture","");
            if(!App.Revoke(revoked)||App.Revoke(revoked))throw new Exception("Cannot invalidate consent");
            File.WriteAllText(Path.Combine(args[0],"revoked.txt"),revoked);
            File.WriteAllText(Path.Combine(args[0],"slow.txt"),App.Issue(f.Handle,"inspect",""));
            var codeUI=App.Issue(f.Handle,"inspect","");
            System.Threading.Tasks.Task.Run(()=>{
                try{File.WriteAllText(Path.Combine(args[0],"worker.txt"),App.Worker("inspect",codeUI,"desktop"));}
                catch(Exception err){File.WriteAllText(Path.Combine(args[0],"worker.txt"),err.ToString());}
            });
            foreach(string mode in new[]{"short","stop","overflow","locked","changed","replay"}){
                var details=mode=="short"?"2,12":mode=="overflow"?"31,15":mode=="locked"?"1,16":"15,10";
                File.WriteAllText(Path.Combine(args[0],mode+".txt"),App.Issue(f.Handle,"record",details));
            }
            foreach(string op in new[]{"inspect","fill","invoke","capture","record","mismatch"}){
                var code=App.Issue(f.Handle,op=="mismatch"?"inspect":op,op=="invoke"?"确认写入":op=="fill"?"测试名称 | 小鲸小枫":"");
                File.WriteAllText(Path.Combine(args[0],op+".txt"),code);
            }
            clock.Start();}catch(Exception err){File.WriteAllText(Path.Combine(args[0],"error.txt"),err.ToString());f.Close();}
        };
        Application.Run(f);
    }
}
