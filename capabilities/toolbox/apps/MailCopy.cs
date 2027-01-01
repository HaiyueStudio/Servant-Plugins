using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    // One short-lived local process per review. The only second request
    // contains the challenge and optional row numbers, never arbitrary text.
    sealed class CopyResult {
        public bool ok{get;set;}
        public string message{get;set;}
        public string code{get;set;}
        public string[] rows{get;set;}
    }
    sealed class CopySession : IDisposable {
        Process child;
        string code;
        internal string[] Open(Pairing row,long number,bool tasks){
            string exe=Path.Combine(Path.GetDirectoryName(typeof(App).Assembly.Location),"servant-tools.exe");
            child=Process.Start(new ProcessStartInfo(exe,"--project-copy"){
                UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,
                RedirectStandardOutput=true,StandardOutputEncoding=Utf8
            });
            var result=Exchange(new{row.id,row.scope,row.name,row.revision,message=number,kind=tasks?"checklist":"document"});
            if(result.rows==null||result.rows.Length==0||String.IsNullOrEmpty(result.code))
                throw new InvalidDataException("预览不可用。");
            code=result.code;
            return result.rows;
        }
        internal string Save(string selection){
            var result=Exchange(new{code,selection});
            return result.message;
        }
        CopyResult Exchange(object data){
            var input=Utf8.GetBytes(Json.Serialize(data)+"\n");
            var output=child.StandardOutput.ReadLineAsync();
            child.StandardInput.BaseStream.Write(input,0,input.Length);
            child.StandardInput.BaseStream.Flush();
            if(!output.Wait(18000)||output.Result==null)
                throw new TimeoutException("未收到结果。请先检查最近成果，避免重复保存。");
            var answer=Json.Deserialize<CopyResult>(output.Result);
            if(!answer.ok)throw new InvalidDataException(answer.message);
            return answer;
        }
        public void Dispose(){
            if(child==null)return;
            try{
                if(!child.HasExited){
                    child.StandardInput.Close();
                    if(!child.WaitForExit(500))child.Kill();
                }
            }catch(IOException){}catch(InvalidOperationException){}
            finally{child.Dispose();child=null;code=null;}
        }
    }

    static Form MailCopy(Pairing row,long number,bool tasks,Func<Form,string,bool> confirm) {
        var f=Panel(tasks?"挑选来信待办":"另存来信文档",592);
        f.ClientSize=new Size(782,592);
        f.StartPosition=FormStartPosition.CenterParent;
        var timer=new Timer{Interval=1000};
        var session=new CopySession();
        var title=Place(f,new Label{AutoEllipsis=true,UseMnemonic=false},24,65,734,29,
            row.Identity+"    ·    收件 #"+number);
        title.AccessibleName="另存来源";
        var counter=Place(f,new Label{TextAlign=ContentAlignment.MiddleRight,AccessibleName="另存时限"},560,22,198,31,"");
        Place(f,new Label(),24,99,734,32,tasks?"仅列出未完成项，已去重。勾选要保存的行，按原顺序生成 Excel。":"核对来信原文。Word 文档会转换基础 Markdown 格式。");
        var list=Place(f,new CheckedListBox{CheckOnClick=true,HorizontalScrollbar=true,IntegralHeight=false,
            AccessibleName="来信待办"},24,138,734,184,"");
        list.Visible=tasks;
        var detail=Place(f,new TextBox{Multiline=true,ReadOnly=true,BackColor=Color.White,ScrollBars=ScrollBars.Vertical,
            AccessibleName="另存内容"},24,tasks?333:138,734,tasks?78:273,"");
        var all=ButtonAt(f,"全选",24,425,99);
        var none=ButtonAt(f,"清空",135,425,99);
        all.Visible=none.Visible=tasks;
        var count=Place(f,new Label{AccessibleName="待办计数"},253,433,201,32,"");
        var close=ButtonAt(f,"关闭",473,425,115);
        var save=ButtonAt(f,tasks?"生成表格":"生成文档",600,425,158);
        Place(f,new Label(),24,480,734,40,"只在当前档案生成本地副本。不会确认收件或投递消息。撤销项目授权不会删除已生成的文件。");
        var status=Place(f,new TextBox{ReadOnly=true,AccessibleName="另存结果"},24,532,734,32,"正在核对来信…");
        string[] rows=null;
        bool busy=true,done=false,checking=false;
        var clock=Stopwatch.StartNew();
        var end=DateTimeOffset.FromUnixTimeSeconds(row.expires);
        Func<int> left=()=>Math.Max(0,(int)Math.Min(120-clock.Elapsed.TotalSeconds,(end-DateTimeOffset.UtcNow).TotalSeconds));
        Action<int> enable=n=>{
            bool ready=!busy&&!done;
            list.Enabled=all.Enabled=none.Enabled=ready;
            close.Enabled=!busy;
            save.Enabled=ready&&(!tasks||n>0);
            count.Text=tasks&&ready?"已选 "+n+" / "+rows.Length+" 项":"";
        };
        Action<string> finish=message=>{
            timer.Stop();busy=false;done=true;
            list.Items.Clear();detail.Clear();rows=null;counter.Text="";
            enable(0);session.Dispose();
            status.Text=message.Replace("\n","  ");status.Focus();status.SelectAll();
        };
        list.ItemCheck+=(o,e)=>enable(list.CheckedItems.Count+(e.NewValue==CheckState.Checked?1:-1));
        list.SelectedIndexChanged+=(o,e)=>detail.Text=list.SelectedIndex<0?"":rows[list.SelectedIndex];
        foreach(var b in new[]{all,none})b.Click+=(o,e)=>{
            for(int i=0;i<list.Items.Count;i++)list.SetItemChecked(i,b==all);
            enable(list.CheckedItems.Count);
        };
        close.Click+=(o,e)=>f.Close();
        save.Click+=async(o,e)=>{
            if(busy||done)return;
            if(left()==0){finish("预览已过期，请重新打开。");return;}
            busy=true;enable(0);
            var selected=tasks?String.Join(",",list.CheckedIndices.Cast<int>().Select(i=>i+1)):null;
            string summary=tasks?"将选中的 "+list.CheckedItems.Count+" 项保存为 Excel？\n编号 "+selected:"将这条来信另存为 Word 文档？";
            if(!confirm(f,summary+"\n"+title.Text+"\n已生成的文件不会随授权撤销而清除。")){
                busy=false;enable(list.CheckedItems.Count);status.Text="未保存。可以继续核对或关闭。";return;
            }
            if(left()==0){finish("预览已过期，请重新打开。");return;}
            status.Text="正在复核授权和原件…";
            try{finish(await Task.Run(()=>session.Save(selected)));}
            catch(Exception ex){finish(ex.Message);}
        };
        timer.Tick+=async(o,e)=>{
            int seconds=left();
            counter.Text="预览还剩 "+seconds+" 秒";
            if(busy||done)return;
            if(seconds==0){finish("预览已过期，请重新打开。");return;}
            if(checking||seconds%5!=0)return;
            checking=true;
            try{
                var records=await Task.Run(()=>Admin(new{op="history",row.id,row.scope,row.name,row.revision}));
                if(!f.IsDisposed&&!done&&!busy&&!records.items.Any(m=>m.inbound&&m.id==number&&m.state=="taken"))
                    finish("收件状态已更新，请返回信箱。");
            }catch(Exception){
                if(!f.IsDisposed&&!done&&!busy)finish("授权已失效或无法核对，请返回信箱。");
            }finally{checking=false;}
        };
        f.Shown+=async(o,e)=>{
            try{
                rows=await Task.Run(()=>session.Open(row,number,tasks));
                if(left()==0){finish("预览已过期。");return;}
                if(tasks){
                    for(int i=0;i<rows.Length;i++)list.Items.Add((i+1)+"    "+rows[i]);
                    list.SelectedIndex=0;
                }else detail.Text=rows[0].Replace("\n","\r\n");
                counter.Text="预览还剩 "+left()+" 秒";
                busy=false;enable(0);timer.Start();
                status.Text=tasks?"点击条目可查看全文并切换勾选。":"文档将保存到该档案的最近成果。";
            }catch(Exception ex){finish(ex.Message);}
        };
        f.FormClosing+=(o,e)=>{if(busy)e.Cancel=true;};
        f.FormClosed+=(o,e)=>{timer.Dispose();session.Dispose();};
        enable(0);
        return f;
    }
}
