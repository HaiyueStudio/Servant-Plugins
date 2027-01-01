using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Windows.Automation;

internal static partial class App {
    // Only explicit target states. Never send keys, click coordinates, open a
    // drop-down or cycle a mixed checkbox trying to reach the requested value.
    internal static bool IsChoice(string op){return op=="check"||op=="select";}
    static string[] ParseChoice(string op,string args){
        var parts=args.Split(new[]{'|','｜'}).Select(p=>p.Trim()).ToArray();
        if(!IsChoice(op)||parts.Length!=2||parts.Any(p=>!ChoiceLabel(p)))
            throw new InvalidDataException("请输入 控件名 | 目标值，两项均为 1–80 个可见字符。");
        if(op=="check"&&parts[1]!="选中"&&parts[1]!="取消")
            throw new InvalidDataException("请输入 复选框名 | 选中 或 复选框名 | 取消。");
        return parts;
    }
    static bool ChoiceLabel(string s){
        return !String.IsNullOrWhiteSpace(s)&&s.Length<=80&&s.Trim()==s&&
            !s.Any(c=>Char.IsControl(c)||Char.GetUnicodeCategory(c)==System.Globalization.UnicodeCategory.Format);
    }
    static string DigestChoice(object value){
        using(var hash=SHA256.Create())
            return BitConverter.ToString(hash.ComputeHash(Utf8.GetBytes(Json.Serialize(value)))).Replace("-","");
    }
    sealed class Choice {
        internal string identity,seal,state;
        internal bool desired;
        internal Action apply;
        internal Func<bool> unchanged;
    }
    static object ChoiceIdentity(AutomationElement element) {
        var c=element.Current;
        var runtime=element.GetRuntimeId();
        if(runtime==null||runtime.Length==0||runtime.Length>64)
            throw new ChoiceProblem("无法核对控件身份。");
        return new{runtime,c.NativeWindowHandle,c.AutomationId,c.ClassName,c.ProcessId};
    }
    sealed class ChoiceProblem:InvalidOperationException {
        internal ChoiceProblem(string description):base(description){}
    }
    static AutomationElement LocateChoice(Ticket t,string op,string name){
        var root=AutomationElement.FromHandle(t.Check());
        var kind=op=="check"?ControlType.CheckBox:ControlType.ComboBox;
        var matches=root.FindAll(TreeScope.Descendants,new AndCondition(
            new PropertyCondition(AutomationElement.ControlTypeProperty,kind),
            new PropertyCondition(AutomationElement.NameProperty,name)));
        if(matches.Count!=1)throw new ChoiceProblem("需要唯一的同名控件。");
        var el=matches[0];
        var state=el.Current;
        if(state.ProcessId!=t.Pid||state.IsOffscreen||state.IsPassword||!state.IsEnabled||
           state.Name!=name||state.ControlType!=kind)
            throw new ChoiceProblem("控件不可操作。");
        return el;
    }
    static AutomationElementCollection ChoiceItems(AutomationElement el,out SelectionPattern selection){
        object pattern;
        if(el.TryGetCurrentPattern(ValuePattern.Pattern,out pattern)||
           el.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit))!=null||
           !el.TryGetCurrentPattern(ExpandCollapsePattern.Pattern,out pattern)||
           ((ExpandCollapsePattern)pattern).Current.ExpandCollapseState!=ExpandCollapseState.Collapsed||
           !el.TryGetCurrentPattern(SelectionPattern.Pattern,out pattern))
            throw new ChoiceProblem("仅支持已收起、不可输入、可核对的单选下拉框。");
        selection=(SelectionPattern)pattern;
        if(selection.Current.CanSelectMultiple)throw new ChoiceProblem("不支持多选框。");
        var children=el.FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.ListItem));
        if(children.Count<1||children.Count>100)
            throw new ChoiceProblem("需要能够在收起状态读取的 1–100 个选项。");
        return children;
    }
    static Choice ReadChoice(Ticket t,string op){
        return ReadChoice(t,op,ParseChoice(op,t.Args));
    }
    static Choice ReadChoice(Ticket t,string op,string[] parts){
        var el=LocateChoice(t,op,parts[0]);
        var details=ChoiceIdentity(el);
        var choice=new Choice();
        object pattern;
        int current;
        if(op=="check"){
            if(!el.TryGetCurrentPattern(TogglePattern.Pattern,out pattern))
                throw new ChoiceProblem("复选框不支持切换。");
            var toggle=(TogglePattern)pattern;
            var value=toggle.Current.ToggleState;
            if(value!=ToggleState.Off&&value!=ToggleState.On)
                throw new ChoiceProblem("复选框处于混合状态，不自动切换。");
            current=(int)value;
            choice.identity=DigestChoice(new{op,parts,details});
            choice.desired=(value==ToggleState.On)==(parts[1]=="选中");
            choice.state=value==ToggleState.On?"on":"off";
            choice.unchanged=()=>toggle.Current.ToggleState==value;
            choice.apply=toggle.Toggle;
        }else{
            SelectionPattern selection;
            var children=ChoiceItems(el,out selection);
            // Offscreen list items are normal inside a collapsed combo. Only
            // use its exact descendant and verify the parent remains visible.
            var items=new List<object>();
            int target=-1;
            current=-1;
            for(int i=0;i<children.Count;i++){
                var item=children[i];
                var c=item.Current;
                string name=c.Name;
                if(c.ProcessId!=t.Pid||c.IsPassword||!ChoiceLabel(name)||
                   !item.TryGetCurrentPattern(SelectionItemPattern.Pattern,out pattern))
                    throw new ChoiceProblem("下拉选项无法核对。");
                var option=(SelectionItemPattern)pattern;
                items.Add(new{name,c.IsEnabled,key=ChoiceIdentity(item)});
                if(option.Current.IsSelected){
                    if(current!=-1)throw new ChoiceProblem("当前选项不唯一。");
                    current=i;
                }
                if(name!=parts[1])continue;
                if(!c.IsEnabled||target!=-1)
                    throw new ChoiceProblem("目标选项重名或已禁用。");
                target=i;
                choice.apply=option.Select;
            }
            if(target<0)throw new ChoiceProblem("没有完全匹配的下拉选项。");
            var selected=selection.Current.GetSelection();
            if(current<0?selected.Length!=0:selected.Length!=1||!Automation.Compare(selected[0],children[current]))
                throw new ChoiceProblem("当前选项不一致。");
            choice.identity=DigestChoice(new{op,parts,details,items});
            choice.unchanged=()=>{
                var now=selection.Current.GetSelection();
                return current<0?now.Length==0:now.Length==1&&Automation.Compare(now[0],children[current]);
            };
            choice.desired=current==target;
            choice.state=current<0?"none":"chosen";
        }
        choice.seal=(choice.desired?"same.":"set.")+DigestChoice(new{choice.identity,current});
        t.Check();
        return choice;
    }

    // Preflight uses an internal read-only, one-use grant. The GUI copies
    // only this digest into the reviewed ticket, never the other option labels.
    internal static string PrepareChoice(Ticket target,string op,string args){
        ParseChoice(op,args);
        string preview="review-"+op;
        var code=Issue(target,preview,args);
        string seal=Worker(preview,code,"desktop");
        if(!(seal.StartsWith("same.")||seal.StartsWith("set."))||seal.Split('.').Length!=2||
            seal.Split('.')[1].Length!=64||!seal.Split('.')[1].All(Uri.IsHexDigit))
            throw new ChoiceProblem("无法核对控件预览。");
        return seal;
    }
    static string ExecuteChoice(Ticket t){
        // TogglePattern has no atomic "set". Two separately reviewed grants
        // for the same window must not race between our read and Toggle().
        // This does not serialize the user or other automation programs.
        if(t.Op.StartsWith("review-"))return ResolveChoice(t,true);
        return WithWindowLock(t,()=>ResolveChoice(t,false));
    }
    static string WithWindowLock(Ticket t,Func<string> action){
        string key=@"Local\ServantChoice_"+DigestChoice(new{t.Pid,t.Start,t.Window});
        using(var gate=new System.Threading.Mutex(false,key)){
            bool held=false;
            try{
                try{held=gate.WaitOne(0);}
                catch(System.Threading.AbandonedMutexException){
                    held=true;
                    throw new ChoiceProblem("上次操作意外结束。请先检查状态并重新授权。");
                }
                if(!held)throw new ChoiceProblem("该窗口正在核对其他操作，本次未执行。");
                return action();
            }finally{if(held)gate.ReleaseMutex();}
        }
    }
    static string ResolveChoice(Ticket t,bool preview){
        var op=preview?t.Op.Substring(7):t.Op;
        Choice plan;
        try{plan=ReadChoice(t,op);}
        catch(ChoiceProblem){throw;}
        catch(Exception){throw new ChoiceProblem("无法核对目标，未尝试更改。");}
        if(preview)return plan.seal;
        if(plan.seal!=t.ChoiceSeal)
            throw new ChoiceProblem("控件、选项或当前状态已变化。未操作，请重新授权。");
        bool unchanged=false;
        try{unchanged=plan.unchanged();}
        catch(Exception){throw new ChoiceProblem("目标无法复核，未执行更改。");}
        if(!unchanged)throw new ChoiceProblem("操作前状态发生变化，请重新授权。");
        t.Check();
        if(!plan.desired){
            try{
                plan.apply();
                // Require two matching observations to catch delayed form
                // rewrites. Never apply a second time or perform a rollback.
                int consecutive=0;
                for(int i=0;i<5&&consecutive<2;i++){
                    System.Threading.Thread.Sleep(i==0?35:110);
                    var after=ReadChoice(t,op);
                    if(plan.identity!=after.identity)throw new InvalidOperationException();
                    consecutive=after.desired?consecutive+1:0;
                }
                if(consecutive<2)throw new InvalidOperationException();
            }catch(Exception){throw new UnverifiedAction();}
        }
        ReplyData=new{changed=!plan.desired,verified=true,submitted=false};
        return (op=="check"?"复选框":"下拉框")+
            (plan.desired?"已符合要求，未重复操作。":"已更改并核对。")+"未点击提交按钮。";
    }
}
