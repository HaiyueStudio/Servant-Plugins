// Only a temporary synthetic LOCALAPPDATA, with one pending request or one active grant.
using System;
using System.IO;
using System.Linq;
using System.Windows.Forms;
using System.Drawing;
using System.Reflection;
using System.Threading.Tasks;

class ProjectsFixture {
    static int result=1;
    static void Require(bool ok,string why){if(!ok)throw new Exception(why);}
    static async Task Until(Func<bool> predicate){
        for(int i=0;i<100;i++){
            if(predicate())return;
            await Task.Delay(60);
        }
        throw new TimeoutException("Expected UI state missing");
    }
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var assembly=Assembly.LoadFrom(Path.GetFullPath(args[0]));
        var type=assembly.GetType("App",true);
        var flags=BindingFlags.NonPublic|BindingFlags.Static;
        int confirmations=0;
        Func<Form,string,bool> confirm=(f,s)=>{
            Require(s.Contains("whale/fixture")&&s.Contains("studio"),"Confirmation scope mismatch");
            confirmations++;
            return args[1]!="cancel";
        };
        using(var form=(Form)type.GetMethod("ProjectForm",flags).Invoke(null,new object[]{confirm})){
            form.ShowInTaskbar=false;
            form.Opacity=0;
            form.Shown+=async(o,e)=>{
                try{
                    Func<string,Button> button=label=>form.Controls.OfType<Button>().Single(c=>c.Text==label);
                    var pending=form.Controls.OfType<ListView>().Single(c=>c.AccessibleName=="待确认请求");
                    var grants=form.Controls.OfType<ListView>().Single(c=>c.AccessibleName=="生效中的授权");
                    var mode=form.Controls.OfType<ComboBox>().Single(c=>c.AccessibleName=="收发方向");
                    var ttl=form.Controls.OfType<ComboBox>().Single(c=>c.AccessibleName=="授权时间");
                    var text=form.Controls.OfType<TextBox>().Single(c=>c.ReadOnly);
                    await Until(()=>button("刷新").Enabled);
                    if(args[1]!="revoke"&&args[1]!="activity"&&args[1]!="expire"){
                        Require(pending.Items.Count==1&&grants.Items.Count==0,"Expected one synthetic request");
                        Require(mode.SelectedIndex==0&&ttl.SelectedIndex==0,"Unsafe defaults");
                        Require(!button("核对并批准").Enabled,"No explicit selection");
                        pending.Items[0].Selected=true;
                        await Until(()=>button("核对并批准").Enabled);
                        Require(pending.Items[0].SubItems[1].Text=="whale/fixture","Actor mismatch");
                        mode.SelectedIndex=2;ttl.SelectedIndex=1;
                        if(args[1]=="rooted"){
                            form.Controls.OfType<CheckBox>().Single().Checked=true;
                            form.Controls.OfType<TextBox>().Single(c=>!c.ReadOnly).Text=@"D:\Fixtures\Synthetic Studio";
                        }
                        button("核对并批准").PerformClick();
                        Require(confirmations==1,"Missing confirmation");
                        if(args[1]=="cancel"){
                            Require(pending.Items.Count==1&&grants.Items.Count==0,"Cancellation ignored");
                            result=0;return;
                        }
                        await Until(()=>button("刷新").Enabled&&grants.Items.Count==1&&pending.Items.Count==0);
                    }
                    Require(grants.Items.Count==1,"Missing grant");
                    grants.Items[0].Selected=true;
                    await Until(()=>button("查看连接配置").Enabled);
                    Require(button("项目收发").Enabled,"Mailbox button missing");
                    Require(button("后台监听指令").Enabled,"Missing inbox command");
                    button("后台监听指令").PerformClick();
                    Require(text.Text=="/tools 后台监听 "+grants.Items[0].SubItems[1].Text,"Unexpected inbox command");
                    Require(text.SelectedText==text.Text,"Command not selected");
                    text.Clear();
                    if(args[1]=="activity"||args[1]=="expire"){
                        Require(button("连接诊断").Enabled,"No diagnostics entry");
                        Exception failure=null;
                        bool finished=false;
                        form.BeginInvoke((Action)(async()=>{
                            var child=Application.OpenForms.Cast<Form>().Single(c=>c.Text=="连接诊断");
                            try{
                                var reload=child.Controls.OfType<Button>().Single(c=>c.Text=="刷新诊断");
                                var clear=child.Controls.OfType<Button>().Single(c=>c.Text=="清除统计");
                                var stats=child.Controls.OfType<ListView>().Single();
                                await Until(()=>reload.Enabled&&clear.Enabled&&stats.Items.Count>=2);
                                if(args[1]=="expire"){
                                    Require(child.Controls.OfType<Label>().Any(c=>c.Text.Contains("P-")),"No initial live code");
                                    await Until(()=>child.Controls.OfType<Label>().Any(c=>c.Text.Contains("授权已过期")));
                                    Require(!clear.Enabled&&stats.Items.Count==0&&!child.Controls.OfType<Label>().Any(c=>c.Text.Contains("P-")),"Stale expired view");
                                    finished=true;return;
                                }
                                Require(stats.Items.Count>=4,"Incomplete diagnostic list");
                                Require(child.Controls.OfType<Label>().Any(c=>c.Text.Contains("P-")),"Missing check number");
                                Require(stats.Items[0].Text=="自检通过","Missing probe or incorrect order");
                                Require(child.Controls.OfType<Label>().Any(c=>c.Text.Contains("本机配置可用")),"Profile unreadable");
                                Require(!child.Controls.Cast<Control>().Any(c=>c.Text.Contains("synthetic")||c.Text.Contains("--project-profile")),"Sensitive content");
                                if(args.Length==3){
                                    using(var frame=new Bitmap(child.Width,child.Height)){
                                        child.DrawToBitmap(frame,new Rectangle(0,0,child.Width,child.Height));
                                        frame.Save(args[2],System.Drawing.Imaging.ImageFormat.Png);
                                    }
                                }
                                stats.Items.Cast<ListViewItem>().First(i=>i.Text=="请求未完成").Selected=true;
                                await Until(()=>child.Controls.OfType<Label>().Any(c=>c.Text.Contains("工具名称和参数")));
                                clear.PerformClick();
                                await Until(()=>reload.Enabled&&!clear.Enabled&&stats.Items.Count==0);
                                Require(!child.Controls.OfType<Label>().Any(c=>c.Text.Contains("P-")),"Stale check number");
                                Require(confirmations==1,"Missing confirmation for clear");
                                finished=true;
                            }catch(Exception ex){failure=ex;}
                            finally{child.Dispose();}
                        }));
                        button("连接诊断").PerformClick();
                        if(failure!=null)throw failure;
                        Require(finished,"Modal test interrupted");
                        await Until(()=>button("刷新").Enabled);
                    }else if(args[1]=="revoke"){
                        button("撤销并清空").PerformClick();
                        Require(confirmations==1,"No revoke confirmation");
                        await Until(()=>button("刷新").Enabled&&grants.Items.Count==0);
                    }else{
                        button("查看连接配置").PerformClick();
                        await Until(()=>text.Text.Length>0);
                        Require(text.Text.Contains("--project-profile")&&!text.Text.Contains("SERVANT_PROJECT_KEY"),"Bad launch config");
                        if(args.Length==3){
                            text.Clear();
                            using(var frame=new Bitmap(form.Width,form.Height)){
                                form.DrawToBitmap(frame,new Rectangle(0,0,form.Width,form.Height));
                                frame.Save(args[2],System.Drawing.Imaging.ImageFormat.Png);
                            }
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
