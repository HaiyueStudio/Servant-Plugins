using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

internal static partial class App {
    static readonly CultureInfo Invariant=CultureInfo.InvariantCulture;
    // Choose a single delimiter from the header. Punctuation in later cells is data.
    static char Delimiter(string text){
        bool quote=false,ascii=false,full=false;
        foreach(char c in text){
            if(c=='"')quote=!quote;
            if(quote)continue;
            if(c=='\t')return c;
            if(c==',')ascii=true;
            if(c=='，')full=true;
            if(c=='\n'||c==';'||c=='；')break;
        }
        return ascii||!full?',':'，';
    }
    static List<string[]> ReadGrid(string text){
        char delimiter=Delimiter(text);
        bool compact=true,within=false;
        for(int i=0;i<text.Length;i++){
            if(text[i]=='"')within=!within;
            if(text[i]=='\n'&&!within){compact=false;break;}
        }
        var rows=new List<string[]>();
        var cells=new List<string>();
        var field=new StringBuilder();
        bool quoted=false,closed=false;
        for(int i=0;i<=text.Length;i++){
            char c=i==text.Length?'\n':text[i];
            if(field.Length>4096)throw new InvalidDataException("单个单元格不能超过 4096 个字符。");
            if(quoted){
                if(i==text.Length)throw new InvalidDataException("缺少结束双引号，请检查第 "+(rows.Count+1)+" 行。");
                if(c!='"'){field.Append(c);continue;}
                if(i+1<text.Length&&text[i+1]=='"'){field.Append('"');i++;continue;}
                quoted=false;closed=true;
                continue;
            }
            bool endRow=c=='\n'||(compact&&(c==';'||c=='；'));
            if(c==delimiter||endRow){
                string value=closed?field.ToString():field.ToString().Trim();
                if(!endRow||closed||cells.Count>0||value.Length>0)cells.Add(value);
                field.Clear();closed=false;
                if(cells.Count>26)throw new InvalidDataException("最多 26 列。");
                if(endRow&&cells.Count>0){
                    if(rows.Count>0&&cells.Count!=rows[0].Length)
                        throw new InvalidDataException(String.Format("第 {0} 行有 {1} 列，请与表头列数相同，共 {2} 列。",rows.Count+1,cells.Count,rows[0].Length));
                    rows.Add(cells.ToArray());cells.Clear();
                    if(rows.Count>1000)throw new InvalidDataException("含表头最多 1000 行。");
                }
            }else if(closed){
                if(!Char.IsWhiteSpace(c))throw new InvalidDataException("结束双引号后应为分隔符，请检查第 "+(rows.Count+1)+" 行。");
            }else if(c=='"'&&String.IsNullOrWhiteSpace(field.ToString())){
                field.Clear();quoted=true;
            }else field.Append(c);
        }
        if(rows.Count<2||rows[0].Any(String.IsNullOrWhiteSpace))
            throw new InvalidDataException("需要完整表头和至少一行数据。");
        return rows;
    }

    enum FormatKind { General, Text, Number, Yuan, Date, Percent }
    sealed class Entry {
        internal string Label;
        internal decimal? Number,Day;
        internal string Formula;
        internal FormatKind Kind;
        internal Entry(string label){Label=label;Kind=FormatKind.Text;}
        internal Entry(decimal number,FormatKind kind,string formula=null){
            Number=number;Kind=kind;Formula=formula;
            if(kind==FormatKind.Date)Day=number;
            Label=kind==FormatKind.Yuan?"¥"+number.ToString("#,##0.00",Invariant):
                kind==FormatKind.Date?DateTime.FromOADate((double)number).ToString("yyyy-MM-dd",Invariant):
                kind==FormatKind.Percent?(100m*number).ToString("0.00",Invariant)+"%":
                number.ToString(Invariant);
        }
    }
    sealed class Table {
        internal readonly List<Entry[]> Rows=new List<Entry[]>();
        internal bool Budget;
        internal string Chart;
        internal int DataRows{get{return Rows.Count-(Budget?2:1);}}
        internal string Summary{
            get{return String.Format("{0} 行数据 · {1} 列",DataRows,Rows[0].Length)+
                (Budget?" · 合计 "+Rows.Last()[3].Label:"");}
        }
    }
    static readonly Regex Numeric=new Regex(@"\A-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?\z",RegexOptions.CultureInvariant);
    static Entry ParseEntry(string value,FormatKind kind,string address){
        if(kind==FormatKind.Text||value.Length==0)return new Entry(value);
        if(kind==FormatKind.Date){
            DateTime day;
            if(DateTime.TryParseExact(value,"yyyy-MM-dd",Invariant,DateTimeStyles.None,out day)&&day.Year>=1901)
                return new Entry((decimal)day.ToOADate(),kind);
            throw new InvalidDataException(address+" 需要有效日期，格式为 yyyy-MM-dd，年份从 1901 开始。");
        }
        if(kind==FormatKind.Percent){
            if(!value.EndsWith("%",StringComparison.Ordinal))throw new InvalidDataException(address+" 请使用 25% 这样的百分比。");
            value=value.Substring(0,value.Length-1);
        }
        if(kind==FormatKind.Yuan){
            if(value[0]=='¥'||value[0]=='￥')value=value.Substring(1).Trim();
            if(Regex.IsMatch(value,@"\A-?[1-9][0-9]{0,2}(?:,[0-9]{3})+(?:\.[0-9]{1,2})?\z"))value=value.Replace(",","");
            int dot=value.IndexOf('.');
            if(dot!=-1&&value.Length-dot>3)throw new InvalidDataException(address+" 金额最多保留两位小数。");
        }
        decimal d;
        if(value.Length<=18&&value.Count(Char.IsDigit)<=15&&Numeric.IsMatch(value)&&
           Decimal.TryParse(value,NumberStyles.AllowDecimalPoint|NumberStyles.AllowLeadingSign,Invariant,out d)){
            return new Entry(kind==FormatKind.Percent?d/100m:d,kind);
        }
        if(kind==FormatKind.General)return new Entry(value);
        throw new InvalidDataException(address+" 需要有效数字，最多 15 位，编号请用[文本]列。");
    }
    static string Address(int col,int row){return ((char)('A'+col)).ToString()+row.ToString(Invariant);}
    static Table DataTableFor(string body,bool budget,string chart=null){
        var source=ReadGrid(body);
        var header=source[0];
        var formats=new FormatKind[header.Length];
        var table=new Table{Budget=budget};
        if(budget){
            if((header.Length!=3&&header.Length!=4)||header[1]!="数量"||header[2]!="单价")
                throw new InvalidDataException("预算表头为 项目,数量,单价，可在末尾加备注列。");
            formats=new[]{FormatKind.Text,FormatKind.Number,FormatKind.Yuan,FormatKind.Text};
            header=header.Take(3).Concat(new[]{"小计"}).Concat(header.Skip(3)).ToArray();
        }else{
            var labels=new Dictionary<string,FormatKind>{
                {"[文本]",FormatKind.Text},{"[数值]",FormatKind.Number},{"[金额]",FormatKind.Yuan},
                {"[日期]",FormatKind.Date},{"[百分比]",FormatKind.Percent}};
            for(int i=0;i<header.Length;i++){
                foreach(var pair in labels){
                    if(!header[i].EndsWith(pair.Key,StringComparison.Ordinal))continue;
                    formats[i]=pair.Value;
                    header[i]=header[i].Substring(0,header[i].Length-pair.Key.Length).Trim();
                    if(header[i].Length==0)throw new InvalidDataException("格式标记前需要列名。");
                    break;
                }
            }
        }
        if(chart!=null){
            CheckChartLayout(chart,header,formats,source.Count-1);
            table.Chart=chart;
        }
        table.Rows.Add(header.Select(v=>new Entry(v)).ToArray());
        decimal total=0m;
        for(int i=1;i<source.Count;i++){
            int n=i+1;
            var row=source[i].Select((v,j)=>ParseEntry(v,formats[j],Address(j,n))).ToList();
            if(budget){
                decimal units=row[1].Number??-1m,price=row[2].Number??-1m;
                if(String.IsNullOrWhiteSpace(row[0].Label)||units<=0m||units>1000000m||price<0m||price>=1000000000m||
                   Decimal.Round(units,3)!=units)
                    throw new InvalidDataException("第 "+n+" 行须有项目名，数量为正数，最多三位小数且不超过一百万，单价须在零到十亿元之间。");
                decimal cost=Decimal.Round(units*price,2,MidpointRounding.AwayFromZero);
                total+=cost;
                if(total>=1000000000000m)throw new InvalidDataException("预算总额过大。");
                row.Insert(3,new Entry(cost,FormatKind.Yuan,String.Format(Invariant,"ROUND(B{0}*C{0},2)",n)));
            }
            table.Rows.Add(row.ToArray());
        }
        if(budget){
            var sum=header.Select(v=>new Entry("")).ToArray();
            sum[0]=new Entry("合计");
            sum[3]=new Entry(total,FormatKind.Yuan,"SUBTOTAL(9,D2:D"+source.Count.ToString(Invariant)+")");
            table.Rows.Add(sum);
        }
        if(chart!=null)CheckChartRows(table);
        return table;
    }
}
