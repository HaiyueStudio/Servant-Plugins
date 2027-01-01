using System;
using System.Linq;
using System.IO.Compression;
using System.Text.RegularExpressions;
using System.Xml.Linq;

internal static partial class App {
    // Each row treatment has six cell formats, indexed by FormatKind.
    static XElement SheetStyles(){
        var styles=XElement.Parse(@"<styleSheet xmlns='http://schemas.openxmlformats.org/spreadsheetml/2006/main'>
        <numFmts count='2'>
          <numFmt numFmtId='164' formatCode='&quot;¥&quot;#,##0.00;[Red](&quot;¥&quot;#,##0.00);&quot;—&quot;'/>
          <numFmt numFmtId='165' formatCode='yyyy-mm-dd'/>
        </numFmts>
        <fonts count='3'>
          <font><sz val='11'/><color rgb='FF183B50'/><name val='Microsoft YaHei'/></font>
          <font><b/><sz val='11'/><color rgb='FFFFFFFF'/><name val='Microsoft YaHei'/></font>
          <font><b/><sz val='11'/><color rgb='FF075851'/><name val='Microsoft YaHei'/></font>
        </fonts>
        <fills count='5'>
          <fill><patternFill patternType='none'/></fill>
          <fill><patternFill patternType='gray125'/></fill>
          <fill><patternFill patternType='solid'><fgColor rgb='FF11645E'/></patternFill></fill>
          <fill><patternFill patternType='solid'><fgColor rgb='FFF1F6FA'/></patternFill></fill>
          <fill><patternFill patternType='solid'><fgColor rgb='FFD7F1E9'/></patternFill></fill>
        </fills>
        <borders count='1'><border/></borders>
        <cellStyleXfs count='1'><xf numFmtId='0' fontId='0' fillId='0' borderId='0'/></cellStyleXfs>
        </styleSheet>");
        var formats=new XElement(X+"cellXfs");
        int[] ids={0,49,0,164,165,10};
        for(int group=0;group<4;group++){
            foreach(int id in ids){
                formats.Add(new XElement(X+"xf",new XAttribute("numFmtId",id),
                    new XAttribute("fontId",group==1?1:group==3?2:0),
                    new XAttribute("fillId",group==0?0:group+1),
                    new XAttribute("borderId",0),new XAttribute("xfId",0),
                    new XAttribute("applyNumberFormat",1),new XAttribute("applyFill",1),
                    new XAttribute("applyFont",1),new XAttribute("applyAlignment",1),
                    new XElement(X+"alignment",new XAttribute("vertical","center"),
                        new XAttribute("wrapText",1),new XAttribute("indent",1))));
            }
        }
        formats.SetAttributeValue("count",formats.Elements().Count());
        styles.Add(formats,new XElement(X+"cellStyles",new XAttribute("count",1),
            new XElement(X+"cellStyle",new XAttribute("name","Normal"),new XAttribute("xfId",0),new XAttribute("builtinId",0))));
        return styles;
    }
    static XElement SheetCell(int j,int n,Entry entry,int group){
        var c=new XElement(X+"c",new XAttribute("r",Address(j,n)),new XAttribute("s",group*6+(int)entry.Kind));
        if(entry.Number.HasValue){
            if(entry.Formula!=null)c.Add(new XElement(X+"f",entry.Formula));
            c.Add(new XElement(X+"v",entry.Number.Value.ToString(Invariant)));
        }else{
            // User text always stays literal, including formula-shaped input.
            string text=Regex.Replace(entry.Label,@"_(?=x[0-9A-Fa-f]{4}_)","_x005F_");
            c.Add(new XAttribute("t","inlineStr"),new XElement(X+"is",new XElement(X+"t",
                new XAttribute(XNamespace.Xml+"space","preserve"),text)));
        }
        return c;
    }
    static int ColumnsWide(string line){return line.Sum(c=>c<128?1:2);}
    static void Spreadsheet(ZipArchive z,XElement types,string title,Table table){
        var rows=table.Rows;
        types.Add(Type("xl/worksheets/sheet1.xml","spreadsheetml.worksheet"),Type("xl/styles.xml","spreadsheetml.styles"));
        string name=new string(title.Where(c=>!":\\/?*[]'".Contains(c)&&!Char.IsControl(c)).Take(31).ToArray()).Trim();
        if(name.Length>0&&Char.IsHighSurrogate(name.Last()))name=name.Substring(0,name.Length-1);
        if(name.Length==0||String.Equals(name,"History",StringComparison.OrdinalIgnoreCase))name="数据";
        // Fixed, non-user-controlled worksheet reference in all chart formulas.
        if(table.Chart!=null)name="源数据";
        Part(z,"xl/workbook.xml",new XElement(X+"workbook",
            new XElement(X+"sheets",new XElement(X+"sheet",new XAttribute("name",name),new XAttribute("sheetId",1),new XAttribute(R+"id","s1"))),
            new XElement(X+"calcPr",new XAttribute("calcId",191029),new XAttribute("fullCalcOnLoad",1))));
        Part(z,"xl/_rels/workbook.xml.rels",new XElement(Rel+"Relationships",Link("s1","worksheet","worksheets/sheet1.xml"),Link("s2","styles","styles.xml")));
        Part(z,"xl/styles.xml",SheetStyles());
        int count=rows[0].Length;
        var widths=Enumerable.Range(0,count).Select(j=>Math.Min(56,Math.Max(15,
            rows.Max(row=>row[j].Label.Split('\n').Max(line=>ColumnsWide(line)))+6))).ToArray();
        var data=new XElement(X+"sheetData");
        for(int i=0;i<rows.Count;i++){
            var row=rows[i];
            int group=i==0?1:(table.Budget&&i==rows.Count-1)?3:i%2==0?2:0;
            int lines=row.Select((v,j)=>v.Label.Split('\n').Sum(line=>Math.Max(1,(ColumnsWide(line)+widths[j]-5)/(widths[j]-4)))).Max();
            data.Add(new XElement(X+"row",new XAttribute("r",i+1),new XAttribute("customHeight",1),
                new XAttribute("ht",Math.Min(408,(group==1||group==3?10:6)+18*lines)),
                row.Select((v,j)=>SheetCell(j,i+1,v,group))));
        }
        Part(z,"xl/worksheets/sheet1.xml",new XElement(X+"worksheet",
            new XElement(X+"sheetPr",new XElement(X+"pageSetUpPr",new XAttribute("fitToPage",1))),
            new XElement(X+"dimension",new XAttribute("ref","A1:"+Address(count-1,rows.Count))),
            new XElement(X+"sheetViews",new XElement(X+"sheetView",new XAttribute("workbookViewId",0),new XAttribute("showGridLines",0),
                new XElement(X+"pane",new XAttribute("state","frozen"),new XAttribute("ySplit",1),new XAttribute("topLeftCell","A2"),new XAttribute("activePane","bottomLeft")))),
            new XElement(X+"cols",widths.Select((width,i)=>new XElement(X+"col",new XAttribute("min",i+1),
                new XAttribute("max",i+1),new XAttribute("width",width),new XAttribute("customWidth",1)))),
            data,new XElement(X+"autoFilter",new XAttribute("ref","A1:"+Address(count-1,1+table.DataRows))),
            new XElement(X+"pageSetup",new XAttribute("paperSize",9),new XAttribute("orientation",count>5||table.Chart!=null?"landscape":"portrait"),
                new XAttribute("fitToWidth",1),new XAttribute("fitToHeight",0)),
            table.Chart==null?null:ChartDrawing(z,types,title,table,name)));
    }
}
