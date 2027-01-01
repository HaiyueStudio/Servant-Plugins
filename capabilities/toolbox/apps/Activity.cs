using System;
using System.Drawing;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    sealed class Usage {
        public string code{get;set;}
        public string label{get;set;}
        public string hint{get;set;}
        public long total{get;set;}
        public long last{get;set;}
    }
    internal static Form ActivityForm(Pairing row, Func<Form,string,bool> confirm) {
        var f=Panel("连接诊断",642);
        f.ClientSize=new Size(952,642);
        f.StartPosition=FormStartPosition.CenterParent;
        var clear=ButtonAt(f,"清除统计",642,14,136);
        var refresh=ButtonAt(f,"刷新诊断",792,14,136);
        Place(f,new TextBox{ReadOnly=true,BorderStyle=BorderStyle.None,BackColor=f.BackColor,
            TabStop=false,AccessibleName="诊断范围"},24,67,904,29,"授权 #"+row.id+"    "+row.Identity);
        var state=Place(f,new Label{AccessibleName="配置状态"},24,100,904,30,"");
        var seen=Place(f,new Label{AccessibleName="上次联系"},24,132,407,30,"");
        var badge=Place(f,new Label{AccessibleName="本次自检号",ForeColor=Color.FromArgb(9,98,85),
            TextAlign=ContentAlignment.MiddleLeft},437,126,491,34,"");
        string code="";
        long until=0;
        Action updateBadge=()=>{
            long remaining=until-DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            badge.Text=remaining>0&&remaining<=120&&!String.IsNullOrEmpty(code)?
                "最近自检号    "+code+"    ·    "+remaining+" 秒后失效":"暂无有效自检号";
        };
        var timer=new System.Windows.Forms.Timer{Interval=1000};
        long expires=0;
        f.Disposed+=(o,e)=>timer.Dispose();
        var list=ProjectList(f,170,261,"授权调用统计",
            new[]{"对端操作 · 最近优先","累计次数","最近一次 · 本机时间","说明"},
            new[]{218,105,205,346});
        var detail=Place(f,new Label{BackColor=Color.White,Padding=new Padding(12,9,12,5),
            AccessibleName="诊断说明"},24,443,904,61,"");
        Place(f,new Label(),24,520,902,109,
            "在受信任的 MCP 客户端调用 servant_probe（无参数），刷新本页，对照两端自检号。编号仅供核对，不能授权。\n这里统计本版对端调用，重复取件按次计。不记录正文和目录。自检号最长有效两分钟，刷新后以最新编号为准。成功连接不代表当前在线，也无法验证 ChatGPT 账号或项目身份。");
        bool busy=false;
        string advice="请先进行连接自检。";
        list.SelectedIndexChanged+=(o,e)=>{
            var hint=list.SelectedItems.Count==1?(string)list.SelectedItems[0].Tag:"";
            detail.Text=String.IsNullOrEmpty(hint)?advice:hint;
        };
        timer.Tick+=(o,e)=>{
            if(DateTimeOffset.UtcNow.ToUnixTimeSeconds()<expires){updateBadge();return;}
            timer.Stop();code="";badge.Text="";clear.Enabled=false;
            list.Items.Clear();seen.Text="";detail.Text="";
            state.Text="授权已过期，请关闭本页后重新配对。";
        };
        f.FormClosing+=(o,e)=>{if(busy)e.Cancel=true;};
        f.Shown+=(o,e)=>refresh.PerformClick();
        foreach(var button in new[]{refresh,clear})button.Click+=async(o,e)=>{
            if(busy)return;
            if(button==clear&&!confirm(f,"清除 "+row.Identity+" 的调用统计和最近联系时间？\n保留授权、消息、回执和收发队列。"))return;
            busy=true;clear.Enabled=refresh.Enabled=false;
            timer.Stop();code="";badge.Text="";list.Items.Clear();seen.Text="";detail.Text="";state.Text="正在核对本机配置…";
            try {
                var op=button==clear?"clearActivity":"diagnostics";
                var data=await Task.Run(()=>Admin(new{op,row.id,row.scope,row.name,row.revision}));
                state.Text=data.configState+"    ·    "+Mode(data.mode)+"    ·    "+
                    (data.bound?"每次核对客户端目录":"未限定目录")+"    ·    有效至 "+When(data.expires);
                seen.Text="最近成功联系    "+(data.contacted==0?"暂无配对时间记录":When(data.contacted));
                expires=data.expires;
                code=data.check;until=Math.Min(data.checkUntil,expires);updateBadge();timer.Start();
                advice="暂无本版调用统计。请检查配置是否已接入对应的 MCP 客户端。";
                foreach(var entry in data.events){
                    bool blocked=!String.IsNullOrEmpty(entry.hint);
                    string note=blocked?"未执行 · 选中查看原因":
                        entry.code=="Connected"?(data.bound?"已初始化，尚未核对目录":"已初始化，未设置目录限制"):
                        entry.code=="Probe"?"未取件、投递或确认消息":
                        entry.code=="Retry"?"已复用原回执，未重复入队":
                        entry.code=="Read"?"已交给对端，不表示本人已读":"已处理";
                    string hint=blocked?entry.hint:note;
                    var item=new ListViewItem(new[]{entry.label,entry.total.ToString(),When(entry.last),note}){
                        Tag=hint,ForeColor=blocked?Color.FromArgb(161,68,18):f.ForeColor};
                    list.Items.Add(item);
                    if(list.Items.Count==1)advice="最近一次    "+entry.label+"    ·    "+hint;
                }
                detail.Text=advice;
                clear.Enabled=list.Items.Count>0||data.contacted>0;
            }catch(Exception ex){
                state.Text="无法核对本机授权。请关闭本页，刷新项目列表后再试。";
                detail.Text=ex.Message;
            }finally{busy=false;refresh.Enabled=true;}
        };
        return f;
    }
}
