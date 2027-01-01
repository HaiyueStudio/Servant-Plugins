using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;

internal static partial class App {
    // Reading grants are separate from edits and exports. Store a small query,
    // not the source text, in the protected one-use ticket.
    internal sealed class Reading {
        public string Source,Hash,Page,Keyword,PreviewHash,Chart;
        public bool Statistics;
        public int Column,Group,Sum,Filter;
        public long Until;
    }
    internal sealed class Extraction { public Reading Query; }
    sealed class Selection {
        internal int Matches,Rows,Numeric,Skipped;
        internal string Total,Text;
        internal bool Truncated,Statistics;
        internal Table Grid;
        internal object Details(){
            return new {kind=Grid==null?"word":"sheet",matched=Matches,rows=Rows,
                numeric=Numeric,skipped=Skipped,total=Total,text=Text,truncated=Truncated,statisticsOnly=Statistics};
        }
        // Cross-version use is only safe when the output has identical content.
        internal string Stamp(){
            using(var buffer=new MemoryStream()){
                using(var writer=new BinaryWriter(buffer,Utf8,true)){
                    writer.Write(Json.Serialize(Details()));
                    // Keep old plain exports compatible. Bind both the projection and the chart
                    // type for new grants, even if the selected cells happen to be identical.
                    if(Grid!=null&&Grid.Chart!=null)writer.Write(Grid.Chart);
                    if(Grid!=null)foreach(var row in Grid.Rows){
                        writer.Write(row.Length);
                        foreach(var cell in row){
                            writer.Write((int)cell.Kind);
                            writer.Write(cell.Label);
                            writer.Write(cell.Number.HasValue?cell.Number.Value.ToString(Invariant):"");
                        }
                    }
                }
                return Fingerprint(buffer.ToArray());
            }
        }
        internal void Compose(string summary,IEnumerable<string> lines){
            var text=new StringBuilder(summary);
            foreach(string line in lines){
                if(text.Length+line.Length+1<=900){
                    text.Append('\n').Append(line);continue;
                }
                text.Append('\n').Append(Clip(line,Math.Max(0,900-text.Length-1)));
                text.Append("…（预览已截断）");Truncated=true;break;
            }
            Text=text.ToString();
        }
    }
    static string Clip(string text,int length){
        if(text.Length<=length)return text;
        if(length>0&&Char.IsHighSurrogate(text[length-1]))length--;
        return text.Substring(0,length);
    }
    static string DisplayLine(string text){
        return Regex.Replace(text,@"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]"," ");
    }
    static bool ContainsLiteral(string text,string term){
        return text.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0;
    }

    sealed class ReadingSource {
        internal string PathName,Hash;
        internal List<string> Paragraphs;
        internal Dictionary<string,Table> Tables=new Dictionary<string,Table>(StringComparer.OrdinalIgnoreCase);
        internal bool Word {get{return Paragraphs!=null;}}
        internal Reading Plan(string page,string keyword,int column,int group,int sum){
            return new Reading{Source=PathName,Hash=Hash,Page=page,Keyword=keyword,
                Column=column,Group=group,Sum=sum,Until=DateTime.UtcNow.AddMinutes(2).Ticks};
        }
        internal Selection Select(Reading plan){
            if(plan.Chart!=null&&(Word||plan.Statistics||plan.Group<0||
               (plan.Chart!="linechart"&&plan.Chart!="columnchart")))
                throw new InvalidDataException("请选分组列。图表不支持仅统计授权。");
            var view=Build(plan);
            view.Statistics=plan.Statistics;
            if(plan.Statistics){
                view.Text=Word?"Word 正文 · "+view.Rows+" 个非空段落 · 匹配 "+view.Matches+" 段":
                    "Excel · 匹配 "+view.Matches+" / "+view.Rows+" 行"+
                    (plan.Sum<0?"":" · 合计 "+(view.Total??"无数值")+" · "+view.Numeric+" 个数值 · 跳过 "+view.Skipped+" 项");
                view.Truncated=false;
            }
            string stamp=view.Stamp();
            if(plan.PreviewHash!=null&&plan.PreviewHash!=stamp)
                throw new InvalidDataException("结果与预览不一致，请重新预览。");
            plan.PreviewHash=stamp;
            return view;
        }
        // Numeric and day ranges compare the stored typed value. Do not coerce
        // identifiers, dates written as text, percentages or formula caches.
        static Func<Entry[],bool> Filter(Reading plan){
            string keyword=plan.Keyword;
            int column=plan.Column;
            if(plan.Filter==0)return row=>keyword.Length==0||
                (column<0?row.Any(c=>ContainsLiteral(c.Label,keyword)):ContainsLiteral(row[column].Label,keyword));
            if(plan.Filter==1){
                if(column<0||keyword.Length==0)throw new InvalidDataException("等于需要选择查找列并填写匹配内容。");
                return row=>String.Equals(row[column].Label,keyword,StringComparison.OrdinalIgnoreCase);
            }
            if(plan.Filter!=2||column<0)throw new InvalidDataException("区间筛选需要指定一列。");
            var bounds=keyword.Split(new[]{".."},StringSplitOptions.None).Select(b=>b.Trim()).ToArray();
            if(bounds.Length!=2||bounds.All(b=>b.Length==0))
                throw new InvalidDataException("区间示例 10..50 或 2026-01-01..2026-12-31。可以省略一端。");
            bool dates=bounds.Any(b=>Regex.IsMatch(b,@"^\d{4}-"));
            Func<string,decimal> parse=v=>ParseEntry(v,dates?FormatKind.Date:FormatKind.Number,"区间边界").Number.Value;
            decimal low=bounds[0]==""?decimal.MinValue:parse(bounds[0]);
            decimal high=bounds[1]==""?decimal.MaxValue:parse(bounds[1]);
            if(low>high)throw new InvalidDataException("区间下限应小于或等于上限。");
            return row=>{
                var cell=row[column];
                decimal? value=dates?cell.Day:Addable(cell)?cell.Number:null;
                return value>=low&&value<=high;
            };
        }
        internal static string Excerpt(string text,string keyword,int limit){
            if(text.Length<=limit)return text;
            int index=text.IndexOf(keyword,StringComparison.OrdinalIgnoreCase);
            int start=Math.Max(0,index-(limit-keyword.Length)/2);
            if(start>0&&Char.IsLowSurrogate(text[start]))start--;
            string body=Clip(text.Substring(start),limit);
            return (start>0?"…":"")+body+(start+body.Length<text.Length?"…":"");
        }
        Selection Build(Reading plan){
            if(plan.Keyword==null||plan.Keyword.Length>128||plan.Keyword.Any(Char.IsControl))
                throw new InvalidDataException("关键字最多 128 字，仅支持单行。");
            var view=new Selection();
            if(Word){
                var matches=Paragraphs.Select((text,i)=>new{text,i}).Where(v=>ContainsLiteral(v.text,plan.Keyword)).ToList();
                view.Matches=matches.Count;view.Rows=Paragraphs.Count;
                view.Compose(String.Format("Word 正文 · {0} 个非空段落 · 匹配 {1} 段（不含表格）",view.Rows,view.Matches),
                    matches.Select(v=>"第 "+(v.i+1)+" 段　"+Excerpt(v.text,plan.Keyword,360)));
                view.Truncated|=matches.Any(v=>v.text.Length>360);
                return view;
            }
            Table table;
            if(!Tables.TryGetValue(plan.Page,out table))throw new InvalidDataException("请选择可读取的工作表。");
            var header=table.Rows[0];
            foreach(int col in new[]{plan.Column,plan.Group,plan.Sum})
                if(col< -1||col>=header.Length)throw new InvalidDataException("请选择有效的列。");
            var rows=table.Rows.Skip(1).Where(Filter(plan)).ToList();
            view.Rows=table.DataRows;view.Matches=rows.Count;
            int sum=plan.Sum,group=plan.Group;
            string title="Excel · "+DisplayLine(plan.Page)+" · 匹配 "+rows.Count+" / "+table.DataRows+" 行";
            if(sum>=0){
                view.Numeric=rows.Count(row=>Addable(row[sum]));
                view.Skipped=rows.Count-view.Numeric;
                view.Total=view.Numeric>0?Sum(rows,sum).ToString(Invariant):null;
                title+="\n"+header[sum].Label+" 合计 "+(view.Total??"无数值")+" · "+view.Numeric+" 个数值 · 跳过 "+view.Skipped+" 项";
            }
            view.Grid=new Table();
            if(group<0){
                view.Grid.Rows.Add(header);
                view.Grid.Rows.AddRange(rows);
            }else{
                var columns=new List<Entry>{header[group],new Entry("匹配行数")};
                if(sum>=0)columns.AddRange(new[]{new Entry("数值项数"),new Entry(header[sum].Label+"合计")});
                view.Grid.Rows.Add(columns.ToArray());
                foreach(var batch in rows.GroupBy(row=>new{row[group].Kind,row[group].Label,row[group].Number})){
                    var cells=new List<Entry>{batch.First()[group],new Entry(batch.Count(),FormatKind.Number)};
                    if(sum>=0){
                        int n=batch.Count(row=>Addable(row[sum]));
                        cells.Add(new Entry(n,FormatKind.Number));
                        cells.Add(n==0?new Entry(""):new Entry(Sum(batch,sum),FormatKind.Number));
                    }
                    view.Grid.Rows.Add(cells.ToArray());
                }
                title+=" · "+view.Grid.DataRows+" 组";
                if(plan.Chart!=null){
                    view.Grid=GroupChart(view.Grid,plan.Chart,sum>=0);
                    title+="\n"+ChartSummary(view.Grid)+"，按首次出现顺序排列";
                }
            }
            // Show the same values that will be exported. Never evaluate formulas or use caches.
            view.Compose(title,view.Grid.Rows.Select(row=>String.Join("　|　",row.Select(c=>DisplayLine(c.Label)))));
            return view;
        }
        // Project the grouped result only. Don't copy any unselected columns, source
        // identifiers or file metadata to an exported chart, including its caches.
        static Table GroupChart(Table groups,string chart,bool sum){
            int metric=sum?3:1;
            var labels=new[]{groups.Rows[0][0].Label,groups.Rows[0][metric].Label};
            CheckChartLayout(chart,labels,new[]{FormatKind.Text,FormatKind.Number},groups.DataRows);
            var result=new Table{Chart=chart};
            result.Rows.Add(labels.Select(label=>new Entry(label)).ToArray());
            foreach(var row in groups.Rows.Skip(1)){
                string group=row[0].Label;
                if(group=="［公式已略］"||group=="［错误值已略］")
                    throw new InvalidDataException("分组含公式或错误值，请更换分组列。");
                if(!row[metric].Number.HasValue)
                    throw new InvalidDataException("部分组没有可合计的数值，不能用零代替。请调整筛选条件或选择不合计。");
                result.Rows.Add(new[]{new Entry(group),row[metric]});
            }
            CheckChartRows(result);
            return result;
        }
        static bool Addable(Entry cell){
            return cell.Number.HasValue&&cell.Kind==FormatKind.Number;
        }
        static decimal Sum(IEnumerable<Entry[]> rows,int col){
            decimal result=rows.Where(r=>Addable(r[col])).Sum(r=>r[col].Number.Value);
            if(result.ToString("0.############################",Invariant).Replace(".","").TrimStart('-','0').Length>15)
                throw new InvalidDataException("合计超过 Excel 的 15 位精度，请缩小范围。");
            return result;
        }
    }
    static Dictionary<string,byte[]> RequireMain(byte[] bytes,string main,string kind){
        var parts=ReadPackage(bytes);
        var types=XmlPart(parts["[Content_Types].xml"]);
        if(!parts.ContainsKey(main)||!types.Elements(CT+"Override").Any(n=>(string)n.Attribute("PartName")=="/"+main&&
            (string)n.Attribute("ContentType")=="application/vnd.openxmlformats-officedocument."+kind+"+xml"))
            throw new InvalidDataException("文件扩展名与内部文档类型不一致。");
        var root=XmlPart(parts["_rels/.rels"]).Elements(Rel+"Relationship")
            .Where(e=>(string)e.Attribute("Type")==R.NamespaceName+"/officeDocument").ToList();
        if(root.Count!=1||((string)root[0].Attribute("Target")??"").TrimStart('/')!=main)
            throw new InvalidDataException("不支持此文档的主部件关系。");
        return parts;
    }
    static ReadingSource LoadReading(string path,string expected){
        byte[] bytes=ReadSource(path);
        var result=new ReadingSource{PathName=path,Hash=Fingerprint(bytes)};
        if(expected!=null&&expected!=result.Hash)throw new InvalidDataException("来源文件已变化，请重新预览。");
        string ext=Path.GetExtension(path).ToLowerInvariant();
        if(ext==".docx"){
            var parts=RequireMain(bytes,"word/document.xml","wordprocessingml.document.main");
            var body=XmlPart(parts["word/document.xml"]).Element(W+"body");
            if(body==null)throw new InvalidDataException("没有正文。");
            foreach(var root in new[]{body,parts.ContainsKey("word/styles.xml")?XmlPart(parts["word/styles.xml"]):null}){
                if(root!=null&&root.Descendants().Any(n=>n.Name==W+"vanish"||n.Name==W+"webHidden"||n.Name==W+"specVanish"))
                    throw new InvalidDataException("文档含隐藏样式，无法预览。");
            }
            result.Paragraphs=body.Elements(W+"p").Select(p=>DisplayLine(String.Concat(
                p.Elements(W+"r").SelectMany(r=>r.Elements()).Select(n=>
                   n.Name==W+"t"?n.Value:n.Name==W+"br"||n.Name==W+"tab"||n.Name==W+"cr"?" ":""))).Trim())
                .Where(v=>v.Length!=0).ToList();
        }else if(ext==".xlsx"){
            ReadWorkbook(RequireMain(bytes,"xl/workbook.xml","spreadsheetml.sheet.main"),result);
        }else throw new InvalidDataException("请选择 DOCX 或 XLSX。");
        return result;
    }
    static Selection CheckedSelection(Reading plan){
        if(plan==null||plan.Until<=DateTime.UtcNow.Ticks)throw new InvalidDataException("授权已过期，请重新预览。");
        return LoadReading(plan.Source,plan.Hash).Select(plan);
    }
    static string ReviewFile(string arg,string scope){
        var view=CheckedSelection(RedeemOnce<Reading>(arg,scope));
        ReplyData=view.Details();
        return view.Text;
    }
    static Draft ExportDraft(Table grid){
        string title=grid.Chart==null?"筛选结果":grid.Rows[0][1].Label+" · 按"+grid.Rows[0][0].Label+"分组";
        return new Draft{Title=Clip(title,128),Grid=grid};
    }
    static string ExportView(Selection view,string scope){
        if(view.Grid==null||view.Matches==0)throw new InvalidDataException("没有可导出的匹配行。");
        var draft=ExportDraft(view.Grid);
        if(view.Grid.Chart!=null)return SaveChart(draft,scope);
        string path=WriteDraft(draft,scope);
        return "已导出 "+view.Grid.DataRows+" 行到 "+path;
    }
    static string ExtractFile(string arg,string scope){
        var view=CheckedSelection(RedeemOnce<Extraction>(arg,scope).Query);
        if(view.Statistics)throw new InvalidDataException("统计授权不能导出表格。");
        return ExportView(view,scope);
    }
}
