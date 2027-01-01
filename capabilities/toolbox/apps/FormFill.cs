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
    static string ApplyFields(Ticket ticket,AutomationElementCollection controls){
        var changes=ParseFields(ticket.Args,ticket.Op=="form");
        // Preflight every field before changing the first. Do not read previous text.
        foreach(var change in changes){
            foreach(AutomationElement el in controls){
                var c=el.Current;
                if(c.ProcessId!=ticket.Pid||c.IsOffscreen||!c.IsEnabled||c.IsPassword||
                   c.ControlType!=ControlType.Edit||c.Name!=change.Name)continue;
                if(change.Field!=null)throw new InvalidOperationException("控件名称有重复，未填写。");
                change.Field=el;
            }
            if(change.Field==null)throw new InvalidOperationException("找不到可写的同名控件，未填写。");
            change.Pattern(ticket);
        }
        int verified=0;
        try {
            foreach(var change in changes) {
                change.Pattern(ticket).SetValue(change.Value);
                if(change.Pattern(ticket).Current.Value!=change.Value)
                    throw new InvalidOperationException("写入结果与预期不同。");
                verified++;
            }
        } catch(Exception) {
            throw new InvalidOperationException(String.Format("已确认 {0}/{1} 项，后续操作已停止。请检查窗口，已写入的内容未自动回滚。",verified,changes.Count));
        }
        return String.Format("已填写并核对 {0} 项，未提交。",verified);
    }
}
