using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows.Automation;

internal static partial class App {
    // A closed vocabulary. A field may occur once, there are no loops, clicks,
    // commands or value substitutions. The JSONL caller only gets a ticket.
    sealed class PlanStep {
        internal string Kind,Name,Value;
        internal string Op {get{return Kind=="填写"?"fill":Kind=="勾选"?"check":"select";}}
        public override string ToString(){return Kind+" | "+Name+" | "+Value;}
    }
    static List<PlanStep> ParsePlan(string args){
        var rows=args.Split(new[]{';','；'});
        if(rows.Length>6||args.Length>480)throw new InvalidDataException("最多 6 步，合计不超过 480 字。");
        var steps=new List<PlanStep>();
        foreach(string row in rows){
            var cells=row.Split(new[]{'|','｜'}).Select(c=>c.Trim(' ')).ToArray();
            int pos=steps.Count+1;
            if(cells.Length!=3||cells.Any(c=>!ChoiceLabel(c)||c.Contains('\u2028')||c.Contains('\u2029'))||
                !(cells[0]=="填写"||cells[0]=="勾选"||cells[0]=="选择"))
                throw new InvalidDataException("第 "+pos+" 步需要动作、控件名、目标值，各 1–80 字。");
            var step=new PlanStep{Kind=cells[0],Name=cells[1],Value=cells[2]};
            if(steps.Any(s=>s.Name==step.Name))throw new InvalidDataException("第 "+pos+" 步控件名重复。");
            if(step.Op=="check"&&step.Value!="选中"&&step.Value!="取消")
                throw new InvalidDataException("第 "+pos+" 步勾选目标只能是选中或取消。");
            steps.Add(step);
        }
        return steps;
    }
    static Choice InspectStep(Ticket t,PlanStep step){
        if(step.Op!="fill")return ReadChoice(t,step.Op,new[]{step.Name,step.Value});
        var root=AutomationElement.FromHandle(t.Check());
        var matches=root.FindAll(TreeScope.Descendants,new AndCondition(
            new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit),
            new PropertyCondition(AutomationElement.NameProperty,step.Name)));
        if(matches.Count!=1)throw new ChoiceProblem("需要唯一的同名输入框。");
        var field=new Change{Field=matches[0],Name=step.Name,Value=step.Value};
        var pattern=field.Pattern(t);
        var previous=pattern.Current.Value;
        if(previous==null||previous.Length>4096)throw new ChoiceProblem("原内容不可核对或过长。");
        string identity=DigestChoice(new{step.Kind,step.Name,step.Value,key=ChoiceIdentity(field.Field)});
        bool same=previous==step.Value;
        t.Check();
        return new Choice{
            identity=identity,desired=same,state=previous.Length==0?"empty":"occupied",
            seal=(same?"same.":"set.")+DigestChoice(new{identity,previous}),
            unchanged=()=>field.Pattern(t).Current.Value==previous,
            apply=()=>pattern.SetValue(step.Value)
        };
    }
    static string ReviewPlan(Ticket t){
        var seals=new List<string>();
        foreach(var step in ParsePlan(t.Args)){
            try{
                var observation=InspectStep(t,step);
                seals.Add(observation.state+"."+observation.seal);
            }catch(Exception ex){
                var problem=ex as ChoiceProblem;
                throw new InvalidOperationException("第 "+(seals.Count+1)+" 步预检失败。"+
                    (problem!=null?problem.Message:"请核对目标窗口、控件及可写状态。"));
            }
        }
        return String.Join(",",seals);
    }
    // No previous text or list of options leaves the inspection process.
    static string PreparePlan(Ticket target,string args){
        var steps=ParsePlan(args);
        var states=new Dictionary<string,string>{
            {"empty","空白"},{"occupied","已有内容"},{"on","已选中"},{"off","未选中"},
            {"none","尚未选择"},{"chosen","已有选择"}
        };
        var seals=Worker("review-plan",Issue(target,"review-plan",args),"desktop").Split(',');
        if(seals.Length!=steps.Count)throw new ChoiceProblem("步骤数量不符。");
        var lines=new List<string>();
        for(int i=0;i<steps.Count;i++){
            var info=seals[i].Split('.');
            if(info.Length!=3||!states.ContainsKey(info[0])||(info[1]!="set"&&info[1]!="same")||
               info[2].Length!=64||!info[2].All(Uri.IsHexDigit))throw new ChoiceProblem("无法核对步骤。");
            lines.Add((i+1)+"   "+steps[i]+"   （"+states[info[0]]+"，"+(info[1]=="same"?"跳过":"更改")+"）");
        }
        target.ChoiceSeal=String.Join(",",seals);
        return String.Join("\n",lines);
    }
    // Caller holds the same per-window mutex as the single-control actions.
    // After each change check BOTH the completed prefix and untouched suffix.
    // A linked field changing to the intended value is still a conflict.
    static string ExecutePlan(Ticket t){
        var steps=ParsePlan(t.Args);
        var seals=t.ChoiceSeal.Split(',');
        if(seals.Length!=steps.Count)throw new ChoiceProblem("步骤数量不符。");
        var before=new Choice[steps.Count];
        int checking=0,completed=0,attempted=0,processing=-1;
        var results=new List<string>();
        Action<int> verify=through=>{
            for(int j=0;j<steps.Count;j++){
                checking=j;
                var current=InspectStep(t,steps[j]);
                if(before[j]==null)before[j]=current;
                if(before[j].identity!=current.identity||
                   (j<=through?!current.desired:current.state+"."+current.seal!=seals[j]))
                    throw new InvalidOperationException();
            }
        };
        try{
            verify(-1);
            for(int i=0;i<steps.Count;i++){
                checking=processing=i;
                var live=InspectStep(t,steps[i]);
                if(live.seal!=before[i].seal||!live.unchanged())throw new InvalidOperationException();
                t.Check();
                if(!live.desired){
                    attempted++;
                    live.apply();
                    System.Threading.Thread.Sleep(35);
                    verify(i);
                    System.Threading.Thread.Sleep(110);
                    verify(i);
                }
                results.Add(live.desired?"unchanged":"changed");
                completed++;
            }
            verify(steps.Count-1);
            t.Check();
        }catch(Exception){
            string phase=processing<0?"预检":completed==steps.Count?"最终核对":"处理第 "+(processing+1)+" 步时";
            int untouched=steps.Count-Math.Max(completed,processing+1);
            FailureProgress=new{total=steps.Count,conflict=checking+1,completed,attempted,unstarted=untouched};
            string message=phase+"发现第 "+(checking+1)+" 步无法核对。共 "+steps.Count+
                " 步，先前核对通过 "+completed+" 步，尝试更改 "+attempted+" 步，未开始 "+untouched+" 步。";
            if(attempted>0)throw new UnverifiedAction(message+"请检查实际结果，未回滚，未点击提交。不要自动重试。");
            throw new InvalidOperationException(message+"未尝试更改，请重新核对授权。");
        }
        ReplyData=new{verified=steps.Count,changed=attempted,steps=results,submitted=false};
        return "已核对 "+steps.Count+" 步，更改 "+attempted+" 项，跳过 "+(steps.Count-attempted)+" 项。未点击提交。";
    }
}
