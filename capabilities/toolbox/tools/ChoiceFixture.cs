// Only the private sample below is offered to WindowForm. No desktop enumeration.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

internal class ChoiceFixture : Form {
    protected override bool ShowWithoutActivation {get{return true;}}
    CheckBox flag;
    CheckBox other;
    ComboBox plan;
    int toggles,changes,submits,confirmations;
    bool rewrite,restore;
    string prompt;
    CheckBox NewFlag(){
        var item=new CheckBox{Text="提醒",AccessibleName="提醒",Left=25,Top=20,Width=150};
        item.CheckedChanged+=async(o,e)=>{
            toggles++;
            if(restore&&item.Checked){
                await Task.Delay(90);
                if(!item.IsDisposed)item.Checked=false;
            }
        };
        return item;
    }
    ChoiceFixture(){
        Text="Servant synthetic choices";ShowInTaskbar=false;Opacity=.02;
        Size=new Size(500,328);
        flag=NewFlag();
        other=new CheckBox{AccessibleName="另一个",Text="另一个",Left=215,Top=20,Width=150};
        var tri=new CheckBox{AccessibleName="混合",Text="混合",Left=25,Top=60,ThreeState=true,CheckState=CheckState.Indeterminate};
        var inactive=new CheckBox{AccessibleName="禁用",Text="禁用",Left=215,Top=60,Enabled=false};
        plan=new ComboBox{AccessibleName="频率",Left=25,Top=105,Width=210,DropDownStyle=ComboBoxStyle.DropDownList};
        plan.Items.AddRange(new[]{"SYNTH_PRIVATE","每天","每周","每月"});
        plan.SelectedIndex=0;
        plan.SelectedIndexChanged+=(o,e)=>{
            changes++;
            if(rewrite&&plan.SelectedIndex==2)plan.SelectedIndex=0;
        };
        var editable=new ComboBox{AccessibleName="可输入",Left=25,Top=153,Width=210};
        editable.Items.AddRange(new[]{"甲","乙"});
        var submit=new Button{AccessibleName="提交",Text="提交",Left=25,Top=210};
        submit.Click+=(o,e)=>submits++;
        Controls.AddRange(new Control[]{flag,other,tri,inactive,plan,editable,submit});
    }

    static void Require(bool condition,string problem){if(!condition)throw new Exception(problem);}
    static async Task Wait(Func<bool> completed){
        for(int n=0;n<220;n++){
            if(completed())return;
            await Task.Delay(40);
        }
        throw new TimeoutException("Picker did not become ready");
    }
    static async Task DrivePicker(bool check,bool cancel){
        Func<Form> find=()=>Application.OpenForms.Cast<Form>().FirstOrDefault(f=>f.Text==(check?"选择复选框":"选择下拉项"));
        await Wait(()=>find()!=null);
        var form=find();
        try{
            form.Opacity=0;
            var controls=form.Controls.OfType<ListBox>().Single(b=>b.AccessibleName=="可用控件");
            var values=form.Controls.OfType<ListBox>().Single(b=>b.AccessibleName=="目标值");
            Func<string,Button> button=name=>form.Controls.OfType<Button>().Single(b=>b.Text==name);
            await Wait(()=>controls.Enabled&&controls.Items.Count>0);
            Require(values.Items.Count==0&&!button("带回设置").Enabled,"Values fetched without a choice");
            Require(!controls.Items.Contains("混合")&&!controls.Items.Contains("禁用")&&!controls.Items.Contains("可输入"),"Unsupported control shown");
            controls.SelectedItem=check?"提醒":"频率";
            Require(controls.SelectedIndex>=0,"Target not found");
            if(!check){
                Require(values.Items.Count==0&&button("读取选项").Enabled,"Implicit option read");
                button("读取选项").PerformClick();
                await Wait(()=>values.Enabled&&values.Items.Count>0);
                Require(values.Items.Count==4,"Choice count");
            }
            values.SelectedItem=check?"选中":"每周";
            Require(button("带回设置").Enabled,"Values not selectable");
            button(cancel?"取消":"带回设置").PerformClick();
        }catch{
            Console.Error.WriteLine("Picker: "+form.Controls.OfType<Label>().Single(b=>b.AccessibleName=="选择状态").Text);
            form.Close();throw;
        }
    }
    object State(){
        return new{flag=flag.Checked,index=plan.SelectedIndex,toggles,changes,submits,confirmations,open=plan.DroppedDown};
    }

    async Task<object> Request(Dictionary<string,string> req){
        string op=req["op"];
        switch(op){
            case "state":return State();
            case "change":plan.SelectedIndex=Int32.Parse(req["index"]);return State();
            case "replace":{
                var previous=flag;
                flag=NewFlag();
                Controls.Add(flag);
                previous.Dispose();
                return State();
            }
            case "duplicate":other.AccessibleName="提醒";return State();
            case "unique":other.AccessibleName="另一个";return State();
            case "alter":plan.Items[3]="季度";return State();
            case "twice":plan.Items[3]="每周";return State();
            case "rewrite":rewrite=true;return State();
            case "restore":restore=true;return State();
            case "rename":Text="Servant renamed";return State();
            case "inspect":return new{ticket=App.Issue(Handle,"inspect","")};
        }
        if(op!="check"&&op!="select")throw new Exception("Unsupported fixture request");
        // A modal picker disables windows on its own thread. Keep the
        // synthetic target on another UI thread, like an independent app.
        var handle=Handle;
        var done=new TaskCompletionSource<Dictionary<string,object>>();
        var thread=new System.Threading.Thread(()=>{
            using(var owner=new Form{ShowInTaskbar=false,Opacity=0}){
                owner.Shown+=async(o,e)=>{
                    try{done.SetResult(await DriveForm(handle,owner,req));}
                    catch(Exception ex){done.SetException(ex);}
                    finally{owner.Close();}
                };
                Application.Run(owner);
            }
        });
        thread.SetApartmentState(System.Threading.ApartmentState.STA);
        thread.IsBackground=true;thread.Start();
        var result=await done.Task;
        result["state"]=State();
        return result;
    }
    async Task<Dictionary<string,object>> DriveForm(IntPtr handle,Form shell,Dictionary<string,string> req){
        string op=req["op"];
        prompt=null;
        using(var gui=App.WindowForm(owner=>new[]{App.Target(handle)},(owner,text)=>{
            confirmations++;prompt=text;return req["mode"]!="cancel";
        })){
            gui.ShowInTaskbar=false;gui.Opacity=0;
            gui.Show(shell);await Task.Delay(80);
            var boxes=gui.Controls.OfType<ComboBox>().ToArray();
            boxes.Single(b=>b.Items.Count==1).SelectedIndex=0;
            string label=op=="check"?"设置勾选":"下拉选择";
            boxes.Single(b=>b.Items.Count>1).SelectedItem=label;
            var texts=gui.Controls.OfType<TextBox>().ToArray();
            var response=texts.Single(b=>b.ReadOnly);
            var binding=texts.Single(b=>b.AccessibleName=="限定桌宠范围");
            binding.Text=req["scope"];
            var details=texts.Single(b=>!b.ReadOnly&&b!=binding);
            details.Text=req["args"];
            if(req["mode"].StartsWith("pick")){
                var picker=DrivePicker(op=="check",req["mode"]=="pickCancel");
                gui.Controls.OfType<Button>().Single(b=>b.Text=="选取控件").PerformClick();
                await picker;
                return new Dictionary<string,object>{{"prompt",prompt},{"text",details.Text}};
            }
            var run=gui.Controls.OfType<Button>().Single(b=>b.Text==(req["mode"]=="run"?"直接执行":"授权给桌宠"));
            run.PerformClick();
            for(int n=0;n<385&&!run.Enabled;n++)await Task.Delay(40);
            if(!run.Enabled)throw new TimeoutException("Fixture UI stuck");
            if(req.ContainsKey("picture")){
                using(var image=new Bitmap(gui.Width,gui.Height)){
                    gui.DrawToBitmap(image,new Rectangle(0,0,gui.Width,gui.Height));
                    image.Save(req["picture"],System.Drawing.Imaging.ImageFormat.Png);
                }
            }
            return new Dictionary<string,object>{{"prompt",prompt},{"text",response.Text}};
        }
    }
    [STAThread] static int Main(string[] args){
        if(args.Length==1&&args[0]=="--tool")return App.Main(args);
        Application.EnableVisualStyles();
        Console.OutputEncoding=new UTF8Encoding(false);
        using(var form=new ChoiceFixture()){
            form.Shown+=async(o,e)=>{
                try{
                    await Task.Delay(100);
                    while(true){
                        string line=await Task.Run(()=>Console.ReadLine());
                        if(line==null)break;
                        var req=App.Json.Deserialize<Dictionary<string,string>>(line);
                        var answer=await form.Request(req);
                        Console.WriteLine(App.Json.Serialize(answer));
                    }
                }catch(Exception ex){Console.Error.WriteLine(ex);Environment.ExitCode=1;}
                finally{form.Close();}
            };
            Application.Run(form);
        }
        return Environment.ExitCode;
    }
}