using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Automation;
using System.Windows.Forms;

internal static partial class App {
    // Local-only discovery. The host has no command or JSONL tool for these
    // operations. The one-use ticket binds each read to one selected window.
    static bool PickerOp(string op){
        return op=="names-fill"||op=="names-check"||op=="names-select"||op=="options-select";
    }
    static bool Pickable(string label){
        return ChoiceLabel(label)&&!label.Contains("|")&&!label.Contains("｜");
    }
    static string DiscoverChoices(Ticket t){
        try{
            var names=new List<string>();
            if(t.Op=="options-select"){
                if(!Pickable(t.Args))throw new ChoiceProblem("控件名称无效。");
                var el=LocateChoice(t,"select",t.Args);
                SelectionPattern selection;
                var children=ChoiceItems(el,out selection);
                foreach(AutomationElement item in children){
                    var c=item.Current;
                    if(c.ProcessId!=t.Pid||c.IsPassword)throw new ChoiceProblem("无法核对选项来源。");
                    if(!c.IsEnabled||!Pickable(c.Name))continue;
                    names.Add(c.Name);
                }
            }else{
                bool check=t.Op=="names-check";
                var kind=t.Op=="names-fill"?ControlType.Edit:check?ControlType.CheckBox:ControlType.ComboBox;
                var root=AutomationElement.FromHandle(t.Check());
                var elements=root.FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,kind));
                if(elements.Count>100)throw new ChoiceProblem("当前窗口同类控件超过 100 个。");
                foreach(AutomationElement item in elements){
                    var c=item.Current;
                    if(c.ProcessId!=t.Pid||c.IsPassword||!c.IsEnabled||c.IsOffscreen||!Pickable(c.Name))continue;
                    object pattern;
                    if(kind==ControlType.Edit){
                        if(!item.TryGetCurrentPattern(ValuePattern.Pattern,out pattern)||
                            ((ValuePattern)pattern).Current.IsReadOnly)continue;
                    }else if(check){
                        if(!item.TryGetCurrentPattern(TogglePattern.Pattern,out pattern)||
                            ((TogglePattern)pattern).Current.ToggleState==ToggleState.Indeterminate)continue;
                    }else if(item.TryGetCurrentPattern(ValuePattern.Pattern,out pattern))continue;
                    names.Add(c.Name);
                }
            }
            t.Check();
            return Json.Serialize(names.GroupBy(s=>s).Where(g=>g.Count()==1).Select(g=>g.Key).ToArray());
        }catch(ChoiceProblem){throw;}
        catch(Exception){throw new ChoiceProblem("未能读取所选窗口的名称。请重新选择。");}
    }

    static Form ChoicePicker(Ticket target,string op){
        bool check=op=="check";
        var f=Panel(check?"选择复选框":"选择下拉项",449);
        f.StartPosition=FormStartPosition.CenterParent;
        Place(f,new Label{AutoEllipsis=true,UseMnemonic=false},24,65,570,29,target.Name+"    ·    "+target.Pid);
        Place(f,new Label(),24,104,275,25,"1    可用控件");
        Place(f,new Label(),320,104,275,25,"2    目标值");
        var controls=Place(f,new ListBox{AccessibleName="可用控件",HorizontalScrollbar=true,IntegralHeight=false},24,134,274,172,"");
        var values=Place(f,new ListBox{AccessibleName="目标值",HorizontalScrollbar=true,IntegralHeight=false},320,134,274,172,"");
        var status=Place(f,new Label{AccessibleName="选择状态"},24,322,570,54,"正在读取控件名称…");
        var read=ButtonAt(f,"读取选项",24,391,134);
        var cancel=ButtonAt(f,"取消",336,391,108);
        var use=ButtonAt(f,"带回设置",456,391,138);
        read.Visible=!check;
        cancel.DialogResult=DialogResult.Cancel;
        f.CancelButton=cancel;
        bool busy=false;
        Action enable=()=>{
            controls.Enabled=values.Enabled=!busy;
            read.Enabled=!busy&&controls.SelectedIndex>=0;
            use.Enabled=read.Enabled&&values.SelectedIndex>=0;
        };
        Func<bool,Task> load=async options=>{
            if(busy)return;
            var box=options?values:controls;
            var action=options?"options-select":"names-"+op;
            string arg=options?(string)controls.SelectedItem:"";
            busy=true;enable();box.Items.Clear();
            status.Text=options?"正在读取该下拉框中的选项…":"正在读取控件名称…";
            try{
                string answer=await Task.Run(()=>Worker(action,Issue(target,action,arg),"desktop"));
                if(f.IsDisposed||f.Disposing)return;
                var labels=Json.Deserialize<string[]>(answer);
                if(labels.Length>100||labels.Any(s=>!Pickable(s)))throw new ChoiceProblem("名称列表无效。");
                box.Items.AddRange(labels);
                status.Text=labels.Length==0?"没有可显示的唯一名称。请核对可访问性支持。":
                    options?"选项只在本窗口显示。请选择一个目标值。":"只列出可识别的控件名称。请选择左侧控件。";
            }catch(Exception ex){if(!f.IsDisposed)status.Text=ex.Message;}
            finally{busy=false;if(!f.IsDisposed)enable();}
        };
        controls.SelectedIndexChanged+=(o,e)=>{
            values.Items.Clear();
            if(controls.SelectedIndex>=0){
                if(check)values.Items.AddRange(new[]{"选中","取消"});
                status.Text=check?"请选择目标状态。带回设置不会切换状态。":"点“读取选项”在本机查看所选下拉框的选项。可能包含个人信息。";
            }
            enable();
        };
        values.SelectedIndexChanged+=(o,e)=>enable();
        read.Click+=async(o,e)=>await load(true);
        use.Click+=(o,e)=>{
            if(!use.Enabled)return;
            f.Tag=controls.SelectedItem+" | "+values.SelectedItem;
            f.DialogResult=DialogResult.OK;
        };
        f.Shown+=async(o,e)=>await load(false);
        enable();
        return f;
    }
}