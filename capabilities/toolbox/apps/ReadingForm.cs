using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    static string PickReading(Form owner){
        using(var picker=new OpenFileDialog{Filter="Office 文件|*.docx;*.xlsx",RestoreDirectory=true,DereferenceLinks=false}){
            return picker.ShowDialog(owner)==DialogResult.OK?picker.FileName:null;
        }
    }
    static bool ConfirmReading(Form owner,string text){
        return MessageBox.Show(owner,text,"核对一次性授权",MessageBoxButtons.OKCancel,MessageBoxIcon.Question,
            MessageBoxDefaultButton.Button2)==DialogResult.OK;
    }
    static ComboBox ReadingChoice(Form f,string title,int x,int width){
        Place(f,new Label(),x,112,width,27,title);
        return Place(f,new ComboBox{AccessibleName=title,DropDownStyle=ComboBoxStyle.DropDownList},x,140,width,31,"");
    }
    static Form ReadingForm(Func<Form,string> choose,Func<Form,string,bool> confirm){
        var f=Panel("正文检索与表格汇总",655);
        f.ClientSize=new Size(972,655);
        var format=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,AccessibleName="结果格式"},282,17,164,32,"");
        format.Items.AddRange(new[]{"普通表格","分组柱状图","分组折线图"});
        format.SelectedIndex=0;
        var inspect=ButtonAt(f,"查看图表",456,12,135);
        var stats=Place(f,new CheckBox{AccessibleName="只授权统计"},613,17,335,34,"只授权统计，省略正文与表格明细");
        var pick=ButtonAt(f,"选择文件",24,60,125);
        var path=Place(f,new TextBox{ReadOnly=true,AccessibleName="来源文件"},164,65,784,28,"本地 DOCX 或 XLSX，最多 4 MiB");
        var page=ReadingChoice(f,"工作表",24,133);
        var column=ReadingChoice(f,"查找列",168,135);
        var method=ReadingChoice(f,"条件",314,99);
        method.Items.AddRange(new[]{"包含","等于","区间"});method.SelectedIndex=0;
        var keyword=Place(f,new TextBox{MaxLength=128,AccessibleName="关键字"},424,140,212,31,"");
        var hint=Place(f,new Label(),424,112,212,27,"关键字（留空选全部）");
        var group=ReadingChoice(f,"分组列",647,145);
        var sum=ReadingChoice(f,"合计列",803,145);
        var note=Place(f,new Label(),24,184,924,31,"只查看文件。发送或导出前，请先预览并核对筛选条件。");
        var grid=new DataGridView{Visible=false,AllowUserToAddRows=false,AllowUserToDeleteRows=false,ReadOnly=true,
            AutoSizeColumnsMode=DataGridViewAutoSizeColumnsMode.DisplayedCells,RowHeadersVisible=false,
            BackgroundColor=Color.White,GridColor=Color.FromArgb(224,233,239),EnableHeadersVisualStyles=false,
            ColumnHeadersHeightSizeMode=DataGridViewColumnHeadersHeightSizeMode.AutoSize,AccessibleName="结果前一百行"};
        grid.ColumnHeadersDefaultCellStyle.BackColor=Color.FromArgb(13,100,94);
        grid.ColumnHeadersDefaultCellStyle.ForeColor=Color.White;
        grid.AlternatingRowsDefaultCellStyle.BackColor=Color.FromArgb(241,246,250);
        grid.SetBounds(24,218,924,160);f.Controls.Add(grid);
        var lines=Place(f,new TextBox{Multiline=true,ReadOnly=true,ScrollBars=ScrollBars.Vertical,
            BackColor=Color.White,AccessibleName="正文段落"},24,218,924,160,"");
        Place(f,new Label(),24,390,607,28,"授权读取时仅返回下框摘要。导出表格时会包含全部匹配结果。");
        var preview=Place(f,new TextBox{ReadOnly=true,ScrollBars=ScrollBars.Vertical,Multiline=true,
            BackColor=Color.White,AccessibleName="桌宠摘要"},24,420,603,100,"");
        var review=ButtonAt(f,"预览结果",646,399,143);
        var save=ButtonAt(f,"本地导出",805,399,143);
        var read=ButtonAt(f,"授权读取",646,452,143);
        var extract=ButtonAt(f,"授权导出",805,452,143);
        var revoke=ButtonAt(f,"撤销授权",805,592,143);
        Place(f,new Label(),24,540,133,31,"限桌宠范围");
        var scope=Place(f,new TextBox{MaxLength=512,AccessibleName="限定桌宠范围"},150,536,477,31,"");
        Place(f,new Label(),646,511,302,68,"请粘贴 /tools 当前范围 的结果。\n一次授权 2 分钟内有效。");
        var status=Place(f,new TextBox{ReadOnly=true,AccessibleName="操作结果"},24,596,765,30,"");
        ReadingSource source=null;
        Reading plan=null;
        Selection view=null;
        bool busy=false;
        string previous=null;
        Action ready=()=>{
            bool loaded=source!=null&&!busy;
            bool sheet=loaded&&!source.Word;
            pick.Enabled=scope.Enabled=stats.Enabled=!busy;
            page.Enabled=column.Enabled=method.Enabled=group.Enabled=sum.Enabled=sheet;
            keyword.Enabled=review.Enabled=loaded;
            format.Enabled=sheet&&!stats.Checked;
            inspect.Enabled=sheet&&view!=null&&view.Grid.Chart!=null;
            save.Enabled=sheet&&view!=null&&view.Matches>0;
            read.Enabled=loaded&&view!=null&&!String.IsNullOrWhiteSpace(scope.Text);
            extract.Enabled=save.Enabled&&read.Enabled&&!stats.Checked;
            revoke.Enabled=!busy&&previous!=null;
        };
        Action clear=()=>{
            plan=null;view=null;preview.Clear();lines.Clear();status.Clear();
            grid.Columns.Clear();grid.Visible=false;lines.Visible=true;
            ready();
        };
        page.SelectedIndexChanged+=(o,e)=>{
            clear();
            if(source==null||source.Word||page.SelectedIndex<0)return;
            var headers=source.Tables[page.Text].Rows[0].Select((c,i)=>(char)('A'+i)+" · "+c.Label).ToArray();
            foreach(var choice in new[]{column,group,sum}){
                choice.Items.Clear();
                choice.Items.Add(choice==column?"全部列":choice==group?"不分组":"不合计");
                choice.Items.AddRange(headers);
                choice.SelectedIndex=0;
            }
        };
        foreach(var choice in new[]{column,group,sum})choice.SelectedIndexChanged+=(o,e)=>clear();
        method.SelectedIndexChanged+=(o,e)=>{
            hint.Text=method.SelectedIndex==2?"含两端，如 10..50":method.SelectedIndex==1?"整格文本":"关键字（留空选全部）";
            clear();
        };
        Action explain=()=>{
            if(source==null||source.Word)return;
            note.Text=format.SelectedIndex==0?"预览前 100 行。忽略隐藏行和公式值。仅合计普通数字，不计文本、日期、时间或百分比。":
                "按分组列汇总，仅导出组名和合计值（不合计时用匹配行数）。按首次出现顺序，不计隐藏行和公式值。";
        };
        format.SelectedIndexChanged+=(o,e)=>{clear();explain();};
        stats.CheckedChanged+=(o,e)=>{if(stats.Checked)format.SelectedIndex=0;clear();};
        inspect.Click+=(o,e)=>{
            if(view==null||view.Grid==null||view.Grid.Chart==null)return;
            using(var dialog=new Form{Text=ChartSummary(view.Grid),StartPosition=FormStartPosition.CenterParent,
                ClientSize=new Size(712,408),MinimumSize=new Size(482,320),ShowInTaskbar=false}){
                var picture=new ChartPreview(f.Font){Dock=DockStyle.Fill};
                dialog.Controls.Add(picture);
                picture.Display(ExportDraft(view.Grid));
                dialog.ShowDialog(f);
            }
        };
        keyword.TextChanged+=(o,e)=>clear();
        scope.TextChanged+=(o,e)=>{status.Clear();ready();};
        pick.Click+=async(o,e)=>{
            if(busy)return;
            string file=choose(f);
            if(file==null)return;
            busy=true;source=null;clear();
            format.SelectedIndex=0;
            path.Text=file;keyword.Clear();method.SelectedIndex=0;
            foreach(var choice in new[]{page,column,group,sum})choice.Items.Clear();
            note.Text="正在检查文件…";
            try{
                source=await Task.Run(()=>LoadReading(file,null));
                if(source.Word)note.Text="仅检索正文普通段落，忽略页眉页脚、文本框、表格及链接。下方显示前 100 个匹配段落。";
                else{
                    page.Items.AddRange(source.Tables.Keys.ToArray());page.SelectedIndex=0;
                    note.Text="预览前 100 行。忽略隐藏行和公式值。仅合计普通数字，不计文本、日期、时间或百分比。";
                }
            }catch(Exception ex){source=null;note.Text="打开失败。"+ex.Message;}
            finally{busy=false;ready();}
        };
        review.Click+=(o,e)=>{
            clear();
            try{
                var query=source.Plan(page.Text,keyword.Text,column.SelectedIndex-1,group.SelectedIndex-1,sum.SelectedIndex-1);
                query.Chart=format.SelectedIndex==1?"columnchart":format.SelectedIndex==2?"linechart":null;
                query.Statistics=stats.Checked;query.Filter=method.SelectedIndex;
                var choice=source.Select(query);
                if(source.Word){
                    lines.Text=String.Join("\r\n",source.Paragraphs.Where(v=>ContainsLiteral(v,query.Keyword)).Take(100).Select(v=>ReadingSource.Excerpt(v,query.Keyword,2000)));
                }else{
                    grid.SuspendLayout();
                    try{
                        lines.Visible=false;grid.Visible=true;
                        foreach(var c in choice.Grid.Rows[0])grid.Columns.Add("c"+grid.Columns.Count,c.Label);
                        foreach(var row in choice.Grid.Rows.Skip(1).Take(100))
                            grid.Rows.Add(row.Select(v=>(object)Clip(v.Label,512)).ToArray());
                        grid.ClearSelection();
                    }finally{grid.ResumeLayout();}
                }
                preview.Text=choice.Text.Replace("\n","\r\n");
                status.Text="匹配 "+choice.Matches+" 项。"+(choice.Truncated?"下框摘要已截断。":"");
                plan=query;view=choice;
            }catch(Exception ex){clear();status.Text="无法预览。"+ex.Message;}
            ready();
        };
        save.Click+=async(o,e)=>{
            if(busy||plan==null)return;
            busy=true;ready();
            try{
                status.Text=await Task.Run(()=>ExportView(LoadReading(plan.Source,plan.Hash).Select(plan),"desktop"));
            }catch(Exception ex){status.Text="未导出。"+ex.Message;}
            finally{busy=false;ready();}
        };
        revoke.Click+=(o,e)=>{
            status.Text=Revoke(previous)?"已撤销上次授权。":"授权已失效或已使用。";
            previous=null;ready();
        };
        foreach(var action in new[]{read,extract})action.Click+=(o,e)=>{
            if(busy||view==null||String.IsNullOrWhiteSpace(scope.Text))return;
            bool export=action==extract;
            string request=export?"授权生成新表格，包含全部 "+view.Grid.DataRows+" 行结果，可能超出预览范围。":
                "只将摘要框内的内容及统计数值返回桌宠。";
            if(export&&view.Grid.Chart!=null)request="授权生成"+ChartSummary(view.Grid)+"，仅含分组名称和"+(plan.Sum<0?"匹配行数":"合计值")+"。";
            if(!export&&view.Statistics)request="只返回统计数值，不含工作表名称、列名或正文。";
            if(!confirm(f,request+"\n"+scope.Text+"\n"+Path.GetFileName(plan.Source)+
                (source.Word?"":" · "+plan.Page)+"\n仅限一次，原件变化即失效。会撤销本窗口上次签发的授权。"))return;
            try{
                plan.Until=DateTime.UtcNow.AddMinutes(2).Ticks;
                var code=export?IssueScoped(new Extraction{Query=plan},scope.Text):IssueScoped(plan,scope.Text);
                Revoke(previous);previous=code;
                status.Text="/tools "+(export?"导出筛选 ":"读取摘要 ")+code;status.Focus();status.SelectAll();
            }catch(Exception ex){status.Text="授权失败。"+ex.Message;}
            ready();
        };
        f.FormClosing+=(o,e)=>{if(busy)e.Cancel=true;};
        ready();return f;
    }
}
