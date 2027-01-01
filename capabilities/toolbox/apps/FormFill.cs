using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows.Automation;

internal static partial class App {
    // Restrict forms to named, visible text fields in the authorized process. Never click Submit.
    sealed class Change {
        internal string Name;
        internal string Value;
        internal AutomationElement Field;
        internal ValuePattern Pattern(Ticket ticket) {
            ticket.Check();
            var state=Field.Current;
            object pattern;
            if(state.ProcessId!=ticket.Pid||state.IsPassword||state.IsOffscreen||!state.IsEnabled||
                    state.Name!=Name||state.ControlType!=ControlType.Edit||
                    !Field.TryGetCurrentPattern(ValuePattern.Pattern,out pattern)||
                    ((ValuePattern)pattern).Current.IsReadOnly)
                throw new InvalidOperationException("输入控件已变化或不可写。");
            return (ValuePattern)pattern;
        }
    }

    static List<Change> ParseFields(string text,bool multi){
        string[] lines=multi?text.Replace("\r","").Split(new[]{'\n',';','；'},StringSplitOptions.RemoveEmptyEntries):new[]{text};
        if(lines.Length<1||lines.Length>6)throw new InvalidDataException("一次只能填写 1–6 项。");
        var changes=new List<Change>();
        foreach(var line in lines){
            var pair=line.Split(new[]{'|','｜'},2);
            if(pair.Length!=2)throw new InvalidDataException("请使用 控件名称 | 内容");
            string name=pair[0].Trim(), value=pair[1].Trim();
            if(name.Length==0||name.Length>80||name.Any(Char.IsControl)||changes.Any(c=>c.Name==name)
               ||value.Length==0||value.Length>1024||value.Any(Char.IsControl))
                throw new InvalidDataException("控件名不能重复，内容需为 1–1024 个可见字符。");
            changes.Add(new Change{Name=name,Value=value});
        }
        return changes;
    }
    static AutomationElement FindField(Ticket ticket,AutomationElementCollection controls,string name){
        AutomationElement found=null;
        foreach(AutomationElement element in controls){
            var c=element.Current;
            if(c.ProcessId!=ticket.Pid||c.IsOffscreen||!c.IsEnabled||c.IsPassword||
               c.ControlType!=ControlType.Edit||c.Name!=name)continue;
            if(found!=null)throw new InvalidOperationException("控件名称有重复，未填写。");
            found=element;
        }
        if(found==null)throw new InvalidOperationException("找不到可写的同名控件，未填写。");
        return found;
    }

    // Dynamic forms can replace/disable a later field, create a duplicate name,
    // or rewrite an earlier value after any SetValue. Never retry or submit.
    static string ApplyFields(Ticket ticket,AutomationElement root,AutomationElementCollection controls){
        var changes=ParseFields(ticket.Args,ticket.Op=="form");
        foreach(var change in changes){
            change.Field=FindField(ticket,controls,change.Name);
            change.Pattern(ticket);
        }
        var names=changes.Select(c=>(Condition)new PropertyCondition(AutomationElement.NameProperty,c.Name)).ToArray();
        Condition selected=names.Length==1?names[0]:new OrCondition(names);
        var query=new AndCondition(new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit),selected);
        int attempted=0,checking=0;
        string phase="";
        try {
            for(int i=0;i<changes.Count;i++){
                var next=changes[i];
                checking=i;
                phase="写入前检查";
                var pattern=next.Pattern(ticket);
                attempted=i+1;
                phase="写入";
                pattern.SetValue(next.Value);
                phase="重新定位";
                ticket.Check();
                var current=root.FindAll(TreeScope.Descendants,query);
                if(current.Count>250)throw new InvalidOperationException();
                for(int j=0;j<changes.Count;j++){
                    checking=j;
                    var field=changes[j];
                    phase="复核控件身份与唯一性";
                    var same=FindField(ticket,current,field.Name);
                    if(!Automation.Compare(field.Field,same))throw new InvalidOperationException();
                    var readable=field.Pattern(ticket);
                    // Only compare requested values that this operation has already written.
                    phase="复核写入结果";
                    if(j<=i&&readable.Current.Value!=field.Value)throw new InvalidOperationException();
                }
            }
        }catch(Exception){
            string message=String.Format(
                "第 {0} 项{1}失败。已尝试写入 {2}/{3} 项，后续操作已停止。请核查表单，未自动回滚或提交。",
                checking+1,phase,attempted,changes.Count);
            if(attempted>0)throw new UnverifiedAction(message);
            throw new InvalidOperationException(message);
        }
        ReplyData=new {verified=changes.Count,submitted=false};
        return String.Format("已填写并核对 {0} 项，未提交。",changes.Count);
    }
}
