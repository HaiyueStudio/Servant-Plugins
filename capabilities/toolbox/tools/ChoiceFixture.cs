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
    bool rewrite,restore,link,rewind,disable;
    TextBox person,city;
    int edits;
    string prompt;
    CheckBox NewFlag(){
        var item=new CheckBox{Text="提醒",AccessibleName="提醒",Left=25,Top=20,Width=150};
        item.CheckedChanged+=async(o,e)=>{
            toggles++;
            if(rewind)person.Text="SYNTH_PRIVATE";
            if(disable)city.Enabled=false;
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
        // The WinForms UIA provider can repeat a notification for the
        // same index. Count actual transitions, including a nested rewrite.
        int lastIndex=plan.SelectedIndex;
        plan.SelectedIndexChanged+=(o,e)=>{
            if(lastIndex==plan.SelectedIndex)return;
            lastIndex=plan.SelectedIndex;
            changes++;
            if(rewrite&&plan.SelectedIndex==2)plan.SelectedIndex=0;
        };
        var editable=new ComboBox{AccessibleName="可输入",Left=25,Top=153,Width=210};
        editable.Items.AddRange(new[]{"甲","乙"});
        var submit=new Button{AccessibleName="提交",Text="提交",Left=25,Top=210};
        submit.Click+=(o,e)=>submits++;
        person=new TextBox{AccessibleName="姓名",Text="SYNTH_PRIVATE",Left=260,Top=105};
        city=new TextBox{AccessibleName="城市",Left=260,Top=153};
        person.TextChanged+=(o,e)=>{edits++;if(link)plan.SelectedIndex=2;};
        city.TextChanged+=(o,e)=>edits++;
        var title=new TextBox{AccessibleName="主题",Left=370,Top=153};
        var secret=new TextBox{AccessibleName="密钥",UseSystemPasswordChar=true,Left=260,Top=210};
        var locked=new TextBox{AccessibleName="只读",ReadOnly=true,Left=370,Top=210};
        Controls.AddRange(new Control[]{flag,other,tri,inactive,plan,editable,submit,person,city,secret,locked,title});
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
    static async Task DriveEditor(Dictionary<string,string> req){
        Func<Form> find=()=>Application.OpenForms.Cast<Form>().FirstOrDefault(editor=>editor.Text.Contains("编辑步骤"));
        await Wait(()=>find()!=null);
        var f=find();
        try{
            f.Opacity=0;
            Func<string,Button> button=label=>f.Controls.OfType<Button>().Single(b=>b.Text==label);
            var list=f.Controls.OfType<ListBox>().Single();
            var kind=f.Controls.OfType<ComboBox>().Single(c=>c.AccessibleName=="动作");
            var name=f.Controls.OfType<ComboBox>().Single(c=>c.AccessibleName=="控件名");
            var value=f.Controls.OfType<TextBox>().Single();
            if(req["mode"]=="editCancel"){
                list.SelectedIndex=0;
                button("移除").PerformClick();
                button("取消").PerformClick();
                return;
            }
            button("读取名称").PerformClick();
            await Wait(()=>name.Enabled);
            Require(name.Items.Contains("姓名")&&name.Items.Contains("城市")&&!name.Items.Contains("密钥")&&
                !name.Items.Contains("只读")&&!name.Items.Contains("SYNTH_PRIVATE"),"Unexpected field availability");
            name.SelectedItem="姓名";value.Text="原始";
            button("添加一步").PerformClick();
            Require(list.Items.Count==1,"Add text step");
            list.SelectedIndex=0;
            value.Text="小鲸";
            button("更新选中行").PerformClick();
            foreach(var action in new[]{"选择","勾选"}){
                kind.SelectedItem=action;
                var picker=DrivePicker(action=="勾选",false);
                button("选取控件").PerformClick();
                await picker;
                button("添加一步").PerformClick();
            }
            Require(list.Items.Count==3,"Add two steps");
            list.SelectedIndex=2;
            button("上移").PerformClick();
            Require(list.SelectedIndex==1&&kind.Text=="勾选","Move check");
            if(req.ContainsKey("picture")){
                using(var image=new Bitmap(f.Width,f.Height)){
                    f.DrawToBitmap(image,new Rectangle(0,0,f.Width,f.Height));
                    image.Save(req["picture"],System.Drawing.Imaging.ImageFormat.Png);
                }
            }
            button("带回步骤").PerformClick();
            Require(f.DialogResult==DialogResult.OK,"Return plan");
        }catch{f.Close();throw;}
    }
    object State(){
        return new{flag=flag.Checked,index=plan.SelectedIndex,toggles,changes,edits,whale=person.Text=="小鲸",maple=person.Text=="小枫",town=city.Text=="杭州",submits,confirmations,open=plan.DroppedDown};
    }

    async Task<object> Request(Dictionary<string,string> req){
        string op=req["op"];
        switch(op){
            case "state":return State();
            case "edit":person.Text="SYNTH_PRIVATE2";return State();
            case "link":link=true;return State();
            case "disable":disable=true;return State();
            case "rewind":rewind=true;return State();
            case "lock":person.ReadOnly=true;return State();
            case "duplicateText":city.AccessibleName="姓名";return State();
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
        if(op!="check"&&op!="select"&&op!="plan")throw new Exception("Unsupported fixture request");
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
            string label=op=="plan"?"组合填表":op=="check"?"设置勾选":"下拉选择";
            boxes.Single(b=>b.Items.Count>1).SelectedItem=label;
            var texts=gui.Controls.OfType<TextBox>().ToArray();
            var response=texts.Single(b=>b.ReadOnly);
            var binding=texts.Single(b=>b.AccessibleName=="限定桌宠范围");
            binding.Text=req["scope"];
            var details=texts.Single(b=>!b.ReadOnly&&b!=binding);
            details.Text=req["args"];
            if(req["mode"].StartsWith("edit")){
                var editor=DriveEditor(req);
                gui.Controls.OfType<Button>().Single(b=>b.Text=="编辑步骤").PerformClick();
                await editor;
                return new Dictionary<string,object>{{"prompt",prompt},{"text",details.Text}};
            }
            if(req["mode"].StartsWith("pick")){
                var picker=DrivePicker(op=="check",req["mode"]=="pickCancel");
                gui.Controls.OfType<Button>().Single(b=>b.Text=="选取控件").PerformClick();
                await picker;
                return new Dictionary<string,object>{{"prompt",prompt},{"text",details.Text}};
            }
            var run=gui.Controls.OfType<Button>().Single(b=>b.Text==(req["mode"]=="run"?"直接执行":"授权给桌宠"));
            run.PerformClick();
            for(int n=0;n<600&&!run.Enabled;n++)await Task.Delay(40);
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