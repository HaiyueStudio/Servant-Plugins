// Only instantiate forms from a local test archive. Never touch Explorer or the clipboard.
using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows.Forms;

class BundleFixture {
    const BindingFlags Flags=BindingFlags.NonPublic|BindingFlags.Static;
    static void Require(bool ok,string why){if(!ok)throw new Exception(why);}
    [STAThread] static int Main(string[] args) {
        try{
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            var app=Assembly.LoadFrom(Path.GetFullPath(args[0])).GetType("App",true);
            if(args[1]=="limit"){
                // Two inert, synthetic payloads registered by the same save routine.
                var save=app.GetMethod("Save",Flags);
                foreach(int length in new[]{32*1024*1024,32*1024*1024,32*1024*1024+1}){
                    Action<Stream> payload=file=>file.SetLength(length);
                    Console.WriteLine(save.Invoke(null,new object[]{"whale/limit",".avi",payload}));
                }
                return 0;
            }
            bool accept=false,mutate=false;
            string selection="";
            Action<string,bool> forbidden=(path,copy)=>{throw new Exception("unexpected desktop action");};
            Func<Form,string,bool> approve=(form,text)=>{
                Require(text.Contains("未加密")&&text.Contains("不会自动发送"),"missing consent");
                selection=text;
                if(mutate)File.AppendAllText(args[2],"changed");
                return accept;
            };
            using(var f=(Form)app.GetMethod("NewOutputForm",Flags).Invoke(null,new object[]{forbidden,approve})){
                f.Show();
                Application.DoEvents();
                var list=f.Controls.OfType<ListView>().Single();
                var code=f.Controls.OfType<TextBox>().Single();
                var kind=f.Controls.OfType<ComboBox>().Single();
                Func<string,Button> button=name=>f.Controls.OfType<Button>().Single(b=>b.Text==name);
                Action<string> click=name=>{button(name).PerformClick();Application.DoEvents();};
                Func<string,bool> visible=text=>f.Controls.OfType<Label>().Any(l=>l.Text.Contains(text));
                var create=button("打包所选");
                Require(!create.Enabled&&list.Items.Count==3,"desktop isolation");
                var ids=list.Items.Cast<ListViewItem>().Select(row=>row.SubItems[3].Text).ToArray();
                list.Items[2].Selected=true;
                Require(!create.Enabled&&button("核对文件").Enabled,"single");
                list.Items[0].Selected=true;
                Application.DoEvents();
                Require(create.Enabled&&!button("核对文件").Enabled&&!button("复制完整路径").Enabled,"multiple");
                using(var bitmap=new Bitmap(f.Width,f.Height)){
                    f.DrawToBitmap(bitmap,new Rectangle(0,0,f.Width,f.Height));
                    bitmap.Save(args[3],System.Drawing.Imaging.ImageFormat.Png);
                }
                click("打包所选");
                Require(selection.Contains(ids[2])&&selection.IndexOf(ids[0])<selection.IndexOf(ids[2])&&
                    !selection.Contains(ids[1])&&create.Enabled,"preview and cancel");
                accept=true;
                mutate=true;
                var original=File.ReadAllBytes(args[2]);
                try{
                    click("打包所选");
                    Require(visible("未能打包")&&create.Enabled,"accept after source changed");
                }finally{File.WriteAllBytes(args[2],original);}
                mutate=false;
                click("打包所选");
                Require(kind.Text=="资料包"&&list.Items.Count==1&&visible("已生成资料包"),"missing archive");
                kind.SelectedIndex=0;
                Require(list.Items.Count==4,"unexpected selection or duplicate");
                list.Items[0].Selected=true;
                list.Items[1].Selected=true;
                Require(!create.Enabled,"must not nest archives");
                code.Text=Console.ReadLine();
                click("接收桌宠成果");
                Require(!kind.Enabled&&list.Items.Count==1&&list.Items[0].SubItems[1].Text=="资料包"&&
                    create.Text=="查看清单"&&create.Enabled&&code.Text=="","handoff isolation");
                click("核对文件");
                Require(visible("SHA-256"),"digest");
                bool checkedList=false;
                using(var timer=new Timer{Interval=100}){
                    timer.Tick+=(o,e)=>{
                        var review=Application.OpenForms.Cast<Form>().SingleOrDefault(g=>g.Text=="资料包清单");
                        if(review==null)return;
                        timer.Stop();
                        var entries=review.Controls.OfType<ListView>().Single();
                        checkedList=entries.Items.Count==4&&entries.Items[3].SubItems[2].Text=="录屏";
                        using(var bitmap=new Bitmap(review.Width,review.Height)){
                            review.DrawToBitmap(bitmap,new Rectangle(0,0,bitmap.Width,bitmap.Height));
                            bitmap.Save(args[3]+".contents.png",System.Drawing.Imaging.ImageFormat.Png);
                        }
                        review.Close();
                    };
                    timer.Start();
                    click("查看清单");
                    Require(checkedList,"wrong contents");
                    app.GetMethod("OutputOperation",Flags).Invoke(null,new object[]{"revokehandoff",list.Items[0].SubItems[3].Text,"whale/fixture"});
                    checkedList=false;
                    timer.Start();
                    click("查看清单");
                    Require(!checkedList&&visible("撤销"),"revoked list still readable");
                }
                click("刷新桌面成果");
                Require(kind.Enabled&&list.Items.Count==4&&list.SelectedItems.Count==0,"desktop reset");
                Console.WriteLine(ids[0]+","+ids[2]);
                f.Close();
            }
            return 0;
        }catch(Exception ex){Console.Error.WriteLine(ex);return 1;}
    }
}
