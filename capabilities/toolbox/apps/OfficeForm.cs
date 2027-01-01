using System;
using System.IO;
using System.Diagnostics;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

internal static partial class App {
    static readonly string[] Operations={"document","weekly","minutes","sheet","budget","columnchart","linechart"};
    static readonly string[] Hints={
        "## 大标题    ### 小标题    **加粗**    - 列表    - [ ] 待办    - [x] 已完成    支持简单 Markdown 表格",
        "本周进展 | 下周计划 | 风险与支持    每个部分都可换行，计划默认显示复选框。",
        "会议决议 | 行动项 | 待确认    用竖线分成三部分，行动项每行一条。",
        "逗号或制表符分列。列名可加 [文本] [日期] [金额] [数值] [百分比]。双引号可包住换行或分隔符。",
        "表头用 项目,数量,单价 或 项目,数量,单价,备注。自动计算每行小计与筛选后合计。",
        "首列为 2–24 个类别，后面为 1–4 列同单位数值。悬停查看明细。Excel 中可编辑源数据和图表。",
        "按输入顺序连线，首列为 2–120 个类别。系列可统一标 [百分比] 或 [金额]。悬停查看明细。"
    };
    static readonly string[] Examples={
        "## 展览筹备\n完成**主展厅**布置，下一步安排联调。\n- [x] 安装展柜\n- [ ] 测试灯光\n\n### 当日安排\n| 时间 | 工作 | 负责人 |\n| --- | --- | --- |\n| 09:00 | 设备检查 | 小鲸 |\n| 10:30 | 引导演练 | 小枫 |",
        "完成窗口选区和录屏测试。\n- 通过 **40 帧** 样片验收。\n|\n完善模板\n补充边界测试\n|\n待确认多屏缩放。",
        "首轮仅提供本地预览。\n|\n小鲸整理验收报告\n小枫校对样例\n|\n下一轮评审时间",
        "编号[文本],日期[日期],任务,进度[百分比],费用[金额]\n001,2027-01-02,\"物料,印刷\",75%,1250.60\n002,2027-01-03,布展,20%,90",
        "项目,数量,单价,备注\n画纸,12,2.50,A4\n铅笔,6,3,2B\n文件夹,2,12.90,蓝色",
        "月份,计划[金额],实际[金额]\n一月,1800,1670\n二月,2200,2320\n三月,1900,1580\n四月,2100,2030",
        "阶段,小鲸[百分比],小枫[百分比]\n第一周,15%,20%\n第二周,43%,32%\n第三周,62%,68%\n第四周,90%,85%"
    };
    static string ReadImport(string path){
        string ext=Path.GetExtension(path).ToLowerInvariant();
        if(!new[]{".csv",".tsv",".txt",".md"}.Contains(ext))throw new InvalidDataException("请使用 UTF-8 文本文件。");
        byte[] bytes=new byte[192004];
        int n=0;
        using(var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Read)){
            while(n<bytes.Length){
                int read=f.Read(bytes,n,bytes.Length-n);
                if(read==0)break;
                n+=read;
            }
        }
        int start=n>=3&&bytes[0]==239&&bytes[1]==187&&bytes[2]==191?3:0;
        string text=Utf8.GetString(bytes,start,n-start).Replace("\r\n","\n").Replace('\r','\n');
        if(text.Length>48000||n==bytes.Length)throw new InvalidDataException("导入的文本超过 48000 字。");
        if(text.IndexOf('\0')!=-1)throw new InvalidDataException("请使用 UTF-8 纯文本。");
        return text;
    }
    sealed class ReportPreview:ScrollableControl {
        Draft draft;
        readonly Font title,heading;
        internal ReportPreview(Font regular){
            Font=regular;
            title=new Font(regular.FontFamily,15,FontStyle.Bold);
            heading=new Font(regular.FontFamily,12,FontStyle.Bold);
            DoubleBuffered=true;AutoScroll=true;
            BackColor=Color.White;
            AccessibleName="文档预览";
        }
        protected override void Dispose(bool disposing){
            if(disposing){title.Dispose();heading.Dispose();}
            base.Dispose(disposing);
        }
        internal void Clear(){Display(null);}
        internal void Display(Draft current){
            draft=current;
            AutoScrollPosition=Point.Empty;
            AccessibleDescription=current==null?"":current.Summary;
            AutoScrollMinSize=new Size(0,LayoutReport(null));
            Invalidate();
        }
        int LayoutReport(Graphics g){
            if(draft==null)return 0;
            int y=15;
            const TextFormatFlags flags=TextFormatFlags.PreserveGraphicsTranslateTransform|TextFormatFlags.WordBreak|TextFormatFlags.NoPrefix|TextFormatFlags.NoPadding;
            int width=Width-46;
            Color teal=Color.FromArgb(13,104,92);
            foreach(var block in draft.Paragraphs.Take(120)){
                if(block.Grid!=null){
                    int column=width/block.Grid[0].Length;
                    int index=0;
                    foreach(var row in block.Grid.Take(20)){
                        int height=12+row.Max(v=>TextRenderer.MeasureText(v,Font,new Size(column-10,0),flags).Height);
                        if(g!=null){
                            using(var fill=new SolidBrush(index==0?teal:index%2==0?Color.FromArgb(227,237,241):Color.FromArgb(244,248,250)))
                                g.FillRectangle(fill,14,y,column*row.Length,height);
                            for(int j=0;j<row.Length;j++)
                                TextRenderer.DrawText(g,row[j].Replace("**",""),Font,new Rectangle(19+column*j,y+6,column-10,height-8),
                                    index==0?Color.White:ForeColor,flags);
                        }
                        index++;y+=height;
                    }
                    y+=12;continue;
                }
                bool headline=block.Style=="Title"||block.Style.StartsWith("Heading");
                Font font=block.Style=="Title"?title:headline?heading:Font;
                string text=block.Text.Replace("**","");
                int size=Math.Max(10,TextRenderer.MeasureText(text,font,new Size(width,0),flags).Height);
                if(g!=null){
                    TextRenderer.DrawText(g,text,font,new Rectangle(14,y,width,size+2),headline||block.Style=="Done"?teal:ForeColor,flags);
                    if(block.Style=="Title")g.DrawLine(Pens.Teal,14,y+size+5,width+14,y+size+5);
                }
                y+=size+(headline?15:9);
            }
            return y+10;
        }
        protected override void OnPaint(PaintEventArgs e){
            base.OnPaint(e);
            var state=e.Graphics.Save();
            e.Graphics.TranslateTransform(0,AutoScrollPosition.Y);
            // GDI text needs the viewport offset propagated explicitly.
            LayoutReport(e.Graphics);
            e.Graphics.Restore(state);
        }
    }
    static void PreviewOffice(Draft draft,ReportPreview paper,DataGridView grid){
        paper.Visible=draft.Grid==null;
        grid.Visible=!paper.Visible;
        if(draft.Grid!=null){
            grid.SuspendLayout();
            try{
                grid.Columns.Clear();
                foreach(var entry in draft.Grid.Rows[0])grid.Columns.Add("col"+grid.Columns.Count,entry.Label);
                foreach(var row in draft.Grid.Rows.Skip(1).Take(100)){
                    int i=grid.Rows.Add(row.Select(v=>(object)v.Label).ToArray());
                    if(draft.Grid.Budget&&i==draft.Grid.DataRows)
                        grid.Rows[i].DefaultCellStyle.BackColor=Color.FromArgb(211,241,231);
                }
                grid.ClearSelection();
            }finally{grid.ResumeLayout();}
            return;
        }
        paper.Display(draft);
    }
    static Form Desktop(){
        var f=Panel("文档与表格",594);
        f.ClientSize=new Size(940,594);
        f.KeyPreview=true;
        f.MinimizeBox=true;
        ButtonAt(f,"检索与汇总",561,12,168).Click+=(o,e)=>{
            using(var dialog=ReadingForm(PickReading,ConfirmReading))dialog.ShowDialog(f);
        };
        ButtonAt(f,"编辑已有文件",742,12,174).Click+=(o,e)=>{
            using(var dialog=RevisionForm())dialog.ShowDialog(f);
        };
        var kind=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,67,170,32,"");
        kind.Items.AddRange(new[]{"Word 文档","工作周报","会议纪要","Excel 表格","采购预算","Excel 柱状图","Excel 折线图"});
        kind.SelectedIndex=0;
        var title=Place(f,new TextBox{MaxLength=128,AccessibleName="文件标题"},206,67,412,30,"工作记录");
        var sample=ButtonAt(f,"填入样例",635,61,132);
        var load=ButtonAt(f,"导入文本",780,61,136);
        var help=Place(f,new Label(),24,113,892,49,Hints[0]);
        var body=Place(f,new TextBox{Multiline=true,ScrollBars=ScrollBars.Both,AcceptsTab=true,
            MaxLength=96000,WordWrap=true,AccessibleName="正文"},24,165,410,304,"");
        var paper=Place(f,new ReportPreview(f.Font),448,165,468,304,"");
        var grid=new DataGridView{Visible=false,AllowUserToAddRows=false,AllowUserToDeleteRows=false,ReadOnly=true,
            AutoSizeColumnsMode=DataGridViewAutoSizeColumnsMode.DisplayedCells,RowHeadersVisible=false,
            BackgroundColor=Color.White,GridColor=Color.FromArgb(224,233,239),EnableHeadersVisualStyles=false,
            ColumnHeadersHeightSizeMode=DataGridViewColumnHeadersHeightSizeMode.AutoSize,AccessibleName="表格预览"};
        grid.ColumnHeadersDefaultCellStyle.BackColor=Color.FromArgb(13,100,94);
        grid.ColumnHeadersDefaultCellStyle.ForeColor=Color.White;
        grid.AlternatingRowsDefaultCellStyle.BackColor=Color.FromArgb(241,246,250);
        grid.Bounds=paper.Bounds;f.Controls.Add(grid);
        var chart=new ChartPreview(f.Font){Bounds=paper.Bounds};
        f.Controls.Add(chart);
        var summary=Place(f,new Label(),24,482,890,36,"右侧为内容预览。生成时创建新文件。");
        var status=Place(f,new TextBox{ReadOnly=true,AccessibleName="保存位置"},24,533,531,32,"文件仅保存在本机。");
        var save=ButtonAt(f,"生成新文件",569,526,161);
        var folder=ButtonAt(f,"打开输出目录",742,526,174);
        var timer=new Timer{Interval=350};
        bool saved=true;
        Func<Draft> prepare=()=>Prepare(Operations[kind.SelectedIndex],title.Text,body.Text);
        Action refresh=()=>{
            timer.Stop();
            try{
                if(String.IsNullOrWhiteSpace(body.Text)){
                    paper.Clear();grid.Visible=false;paper.Visible=true;
                    summary.Text="右侧为内容预览。生成时创建新文件。";return;
                }
                var draft=prepare();
                if(draft.Grid!=null&&draft.Grid.Chart!=null){
                    paper.Clear();paper.Visible=false;grid.Visible=false;
                    chart.Display(draft);
                    summary.Text=ChartSummary(draft.Grid)+"    导出后可在 Excel 中编辑源数据。";
                    return;
                }
                PreviewOffice(draft,paper,grid);
                summary.Text=draft.Summary+(draft.Grid==null?"    内容预览最多 120 段，每表 20 行":"    预览前 100 行");
            }catch(Exception ex){
                paper.Clear();paper.Visible=true;grid.Visible=false;summary.Text=ex.Message;
            }
        };
        timer.Tick+=(o,e)=>refresh();
        EventHandler modified=(o,e)=>{
            if(chart.Visible)chart.Display(null);
            saved=false;status.Text="生成文件后，这里会显示保存路径。";help.Text=Hints[kind.SelectedIndex];
            timer.Stop();timer.Start();
        };
        title.TextChanged+=modified;body.TextChanged+=modified;kind.SelectedIndexChanged+=modified;
        Func<bool> discard=()=>saved||String.IsNullOrWhiteSpace(body.Text)||
            MessageBox.Show(f,"当前内容还没有生成文件，确定放弃编辑吗？","文档与表格",
                MessageBoxButtons.OKCancel,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.OK;
        sample.Click+=(o,e)=>{
            if(discard()){body.Text=Examples[kind.SelectedIndex].Replace("\n","\r\n");refresh();}
        };
        load.Click+=(o,e)=>{
            using(var picker=new OpenFileDialog{Filter="UTF-8 文本|*.md;*.txt;*.csv;*.tsv",RestoreDirectory=true}){
                if(picker.ShowDialog(f)!=DialogResult.OK)return;
                try{
                    string content=ReadImport(picker.FileName);
                    if(!discard())return;
                    var ext=Path.GetExtension(picker.FileName).ToLowerInvariant();
                    kind.SelectedIndex=ext==".csv"||ext==".tsv"?(Math.Max(3,kind.SelectedIndex)):0;
                    title.Text=Path.GetFileNameWithoutExtension(picker.FileName);
                    body.Text=content.Replace("\n","\r\n");refresh();
                }catch(Exception ex){status.Text=ex.Message;}
            }
        };
        save.Click+=(o,e)=>{
            try{
                string path=WriteDraft(prepare(),"desktop");
                saved=true;status.Text=path;status.SelectAll();status.Focus();
            }catch(Exception ex){status.Text=ex.Message;}
        };
        folder.Click+=(o,e)=>{
            try{
                var dir=Path.Combine(Home,"output",ScopeKey("desktop"));
                Directory.CreateDirectory(dir);
                Process.Start(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe"),"\""+dir+"\"");
            }catch(Exception ex){status.Text=ex.Message;}
        };
        f.KeyDown+=(o,e)=>{if(e.Control&&e.KeyCode==Keys.S){e.SuppressKeyPress=true;save.PerformClick();}};
        f.FormClosing+=(o,e)=>{if(e.CloseReason==CloseReason.UserClosing&&!discard())e.Cancel=true;};
        f.FormClosed+=(o,e)=>{timer.Dispose();};
        return f;
    }
}
