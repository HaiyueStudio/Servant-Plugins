using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    static Form PlanEditor(Ticket target,string draft){
        var steps=String.IsNullOrWhiteSpace(draft)?new List<PlanStep>():ParsePlan(draft);
        var f=Panel("组合填表   ·   编辑步骤",540);
        f.StartPosition=FormStartPosition.CenterParent;
        Place(f,new Label{AutoEllipsis=true,UseMnemonic=false},24,62,570,28,target.Name+"    ·    "+target.Pid);
        Place(f,new Label(),24,100,399,28,"执行顺序    选中一行可以调整顺序或修改内容");
        var count=Place(f,new Label(),480,100,113,28,"");
        var list=Place(f,new ListBox{AccessibleName="步骤",HorizontalScrollbar=true,IntegralHeight=false},24,130,435,151,"");
        var up=ButtonAt(f,"上移",475,130,119);
        var down=ButtonAt(f,"下移",475,182,119);
        var remove=ButtonAt(f,"移除",475,235,119);
        Place(f,new Label(),24,300,96,26,"动作");
        Place(f,new Label(),134,300,176,26,"控件名");
        Place(f,new Label(),332,300,240,26,"目标值");
        var kind=Place(f,new ComboBox{AccessibleName="动作",DropDownStyle=ComboBoxStyle.DropDownList},24,329,100,30,"");
        kind.Items.AddRange(new[]{"填写","勾选","选择"});
        var name=Place(f,new ComboBox{AccessibleName="控件名",MaxLength=100},134,329,186,30,"");
        var value=Place(f,new TextBox{AccessibleName="目标值",MaxLength=100},332,329,262,30,"");
        var pick=ButtonAt(f,"读取名称",24,379,124);
        var add=ButtonAt(f,"添加一步",332,379,124);
        var replace=ButtonAt(f,"更新选中行",470,379,124);
        var status=Place(f,new Label{AccessibleName="编辑状态",UseMnemonic=false},24,433,570,48,"");
        var cancel=ButtonAt(f,"取消",332,486,124);
        var done=ButtonAt(f,"带回步骤",470,486,124);
        cancel.DialogResult=DialogResult.Cancel;
        f.CancelButton=cancel;
        bool busy=false;
        Action sync=()=>{
            int i=list.SelectedIndex;
            count.Text=steps.Count+"  /  6 步";
            up.Enabled=!busy&&i>0;
            down.Enabled=!busy&&i>=0&&i<steps.Count-1;
            replace.Enabled=remove.Enabled=!busy&&i>=0;
            add.Enabled=!busy&&steps.Count<6;
            done.Enabled=!busy&&steps.Count>0;
            list.Enabled=kind.Enabled=name.Enabled=value.Enabled=pick.Enabled=!busy;
        };
        kind.SelectedIndexChanged+=(o,e)=>{
            name.Items.Clear();name.Text="";value.Clear();
            pick.Text=kind.SelectedIndex==0?"读取名称":"选取控件";
            status.Text=kind.SelectedIndex==0?"可读取可写输入框的名称。请勿填写敏感内容。":
                kind.SelectedIndex==1?"目标值填选中或取消。也可点选取控件。":"目标值需为完整选项名。也可点选取控件。";
        };
        kind.SelectedIndex=0;
        list.SelectedIndexChanged+=(o,e)=>{
            sync();
            if(list.SelectedIndex<0)return;
            var step=steps[list.SelectedIndex];
            kind.SelectedItem=step.Kind;name.Text=step.Name;value.Text=step.Value;
        };
        Action<int> draw=index=>{
            list.Items.Clear();
            for(int i=0;i<steps.Count;i++)list.Items.Add((i+1)+"    "+steps[i]);
            list.SelectedIndex=index;
            if(index<0){name.Text="";value.Clear();}
            sync();
        };
        Action<int> move=delta=>{
            int i=list.SelectedIndex;
            var step=steps[i];
            steps.RemoveAt(i);
            if(delta!=0)steps.Insert(i+delta,step);
            draw(Math.Min(i+delta,steps.Count-1));
            status.Text="已调整步骤。只会执行上方列表中的内容。";
        };
        up.Click+=(o,e)=>move(-1);
        down.Click+=(o,e)=>move(1);
        remove.Click+=(o,e)=>move(0);
        pick.Click+=async(o,e)=>{
            try{
                if(kind.SelectedIndex!=0){
                    using(var picker=ChoicePicker(target,kind.SelectedIndex==1?"check":"select")){
                        if(picker.ShowDialog(f)==DialogResult.OK){
                            var pair=((string)picker.Tag).Split('|');
                            name.Text=pair[0].Trim();value.Text=pair[1].Trim();
                            status.Text="已选取。请点添加一步或更新选中行。";
                        }
                    }
                    return;
                }
                busy=true;sync();
                status.Text="正在读取可写控件的名称…";
                var answer=await Task.Run(()=>Worker("names-fill",Issue(target,"names-fill",""),"desktop"));
                if(f.IsDisposed)return;
                var names=Json.Deserialize<string[]>(answer);
                name.Items.Clear();name.Items.AddRange(names);
                status.Text=names.Length==0?"未找到可用输入框。":"已读取名称。请从控件名下拉框选择并填写目标值。";
            }catch(Exception ex){if(!f.IsDisposed)status.Text=ex.Message;}
            finally{busy=false;if(!f.IsDisposed)sync();}
        };
        Func<List<PlanStep>,string> encode=items=>String.Join("；",items.Select(s=>s.ToString()));
        Action<bool> save=overwrite=>{
            try{
                var candidate=new PlanStep{Kind=kind.Text,Name=name.Text,Value=value.Text};
                if(!ChoiceLabel(candidate.Name)||!ChoiceLabel(candidate.Value)||
                    (name.Text+value.Text).IndexOfAny(new[]{'|','｜',';','；'})>=0)
                    throw new InvalidOperationException("名称和目标各需 1–80 字，不含首尾空格、分号、竖线或控制字符。");
                var items=new List<PlanStep>(steps);
                if(overwrite)items[list.SelectedIndex]=candidate;
                else items.Add(candidate);
                steps=ParsePlan(encode(items));
                draw(-1);
                status.Text="已保存到上方列表。可以继续添加或带回步骤。";
            }catch(Exception ex){status.Text=ex.Message;}
        };
        add.Click+=(o,e)=>save(false);
        replace.Click+=(o,e)=>save(true);
        done.Click+=(o,e)=>{
            var i=list.SelectedIndex;
            if((name.Text!=""||value.Text!="")&&(i<0||name.Text!=steps[i].Name||
               value.Text!=steps[i].Value||kind.Text!=steps[i].Kind)){
                status.Text="当前内容还未保存。请先添加一步或更新选中行。";
                return;
            }
            f.Tag=encode(steps);
            f.DialogResult=DialogResult.OK;
        };
        draw(-1);
        return f;
    }
}
