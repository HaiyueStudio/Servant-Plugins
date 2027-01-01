using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Collections.Generic;
using System.Xml.Linq;

internal static partial class App {
    // Cross-plugin handoff accepts a typed local chart draft, never a source
    // path, SQL, output destination, Office instruction or arbitrary operation.
    sealed class ChartOffer {
        public int V{get;set;}
        public string Title{get;set;}
        public string Body{get;set;}
        public string Chart{get;set;}
        public long Created{get;set;}
        public long Until{get;set;}
    }
    static string ReceiveChart(string code,string scope){
        var draft=RedeemOnce<ChartOffer>(code,scope,true);
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        if(draft==null||draft.V!=1||String.IsNullOrWhiteSpace(draft.Title)||String.IsNullOrWhiteSpace(draft.Body)||
           (draft.Chart!="columnchart"&&draft.Chart!="linechart"))
            throw new InvalidDataException("图表草稿格式不正确。");
        if(draft.Created>now||draft.Created<=now-120||draft.Until<=now||draft.Until>draft.Created+120)
            throw new InvalidDataException("图表草稿已过期，请重新生成。");
        return SaveChart(Prepare(draft.Chart,draft.Title,draft.Body),scope);
    }
    static readonly string[] ChartColors={"087F79","D06828","486BCE","9B4788"};
    static string ChartSummary(Table table){
        return (table.Chart=="columnchart"?"柱状图":"折线图")+" · "+table.DataRows+" 个类别 · "+
            (table.Rows[0].Length-1)+" 个系列";
    }
    static FormatKind SeriesUnit(FormatKind kind){
        return kind==FormatKind.General?FormatKind.Number:kind;
    }
    static void CheckLabels(IEnumerable<string> labels,string kind){
        var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach(string label in labels){
            if(String.IsNullOrWhiteSpace(label)||label.Length>64||label.Any(Char.IsControl))
                throw new InvalidDataException(kind+"须为 1 至 64 字的单行文本。");
            if(!seen.Add(label.Trim()))throw new InvalidDataException(kind+"不能重复。");
        }
    }
    static void CheckChartLayout(string op,string[] header,FormatKind[] formats,int categories){
        int max=op=="columnchart"?24:120;
        if(header.Length<2||header.Length>5)throw new InvalidDataException("首列为类别，后面需要 1 至 4 个数值系列。");
        if(categories<2||categories>max)throw new InvalidDataException("图表需要 2 至 "+max+" 个类别。");
        CheckLabels(header,"列名");
        if(formats[0]!=FormatKind.General&&formats[0]!=FormatKind.Text)
            throw new InvalidDataException("首列为类别文本，日期请直接填写，不加格式标记。");
        formats[0]=FormatKind.Text;
        var unit=SeriesUnit(formats[1]);
        if(unit==FormatKind.Text||unit==FormatKind.Date||formats.Skip(1).Any(f=>SeriesUnit(f)!=unit))
            throw new InvalidDataException("系列须为同一单位的数值、金额或百分比。");
    }
    static void CheckChartRows(Table table){
        CheckLabels(table.Rows.Skip(1).Select(row=>row[0].Label),"类别");
        for(int i=1;i<table.Rows.Count;i++){
            var row=table.Rows[i];
            for(int j=1;j<row.Length;j++)
                if(!row[j].Number.HasValue)throw new InvalidDataException(Address(j,i+1)+" 需要有效数字，不可留空。");
        }
    }

    const string DrawingBase="http://schemas.openxmlformats.org/drawingml/2006/";
    static readonly XNamespace ChartNs=DrawingBase+"chart",Art=DrawingBase+"main",Anchor=DrawingBase+"spreadsheetDrawing";
    static XElement Cv(string key,object value){
        return new XElement(ChartNs+key,new XAttribute("val",value));
    }
    static string AxisFormat(FormatKind kind){
        return kind==FormatKind.Percent?"0.00%":kind==FormatKind.Yuan?"\"¥\"#,##0.00":"General";
    }
    // The only formulas in a chart are absolute, generated references to this workbook.
    // Cache the same points for readers which don't recalculate on open.
    static XElement SourceRef(string name,Table table,int col,bool header,bool numeric){
        XNamespace c=ChartNs;
        string prefix=numeric?"num":"str";
        int start=header?0:1, count=header?1:table.DataRows;
        string column="$"+(char)('A'+col)+"$";
        string formula="'"+name+"'!"+column+(start+1).ToString(Invariant)+
            (header?"":":"+column+(count+1).ToString(Invariant));
        var cache=new XElement(c+(prefix+"Cache"),
            numeric?new XElement(c+"formatCode",AxisFormat(table.Rows[1][col].Kind)):null,Cv("ptCount",count));
        for(int i=0;i<count;i++){
            Entry e=table.Rows[start+i][col];
            cache.Add(new XElement(c+"pt",new XAttribute("idx",i),
                new XElement(c+"v",numeric?e.Number.Value.ToString(Invariant):e.Label)));
        }
        return new XElement(c+(prefix+"Ref"),new XElement(c+"f",formula),cache);
    }
    static XElement ChartSeries(string name,Table table,int col,bool line){
        XNamespace c=ChartNs;
        var fill=new XElement(Art+"solidFill",new XElement(Art+"srgbClr",new XAttribute("val",ChartColors[col-1])));
        return new XElement(c+"ser",Cv("idx",col-1),Cv("order",col-1),
            new XElement(c+"tx",SourceRef(name,table,col,true,false)),
            new XElement(c+"spPr",line?new XElement(Art+"ln",new XAttribute("w",28575),fill):fill),
            line?new XElement(c+"marker",Cv("symbol",table.DataRows>24?"none":"circle"),Cv("size",5),
                new XElement(c+"spPr",fill,new XElement(Art+"ln",fill))):null,
            new XElement(c+"cat",SourceRef(name,table,0,false,false)),
            new XElement(c+"val",SourceRef(name,table,col,false,true)),
            line?Cv("smooth",0):null);
    }
    static XElement ChartPart(string title,string name,Table table){
        XNamespace c=ChartNs;
        bool line=table.Chart=="linechart";
        var plot=new XElement(c+(line?"lineChart":"barChart"),
            line?null:Cv("barDir","col"),Cv("grouping",line?"standard":"clustered"),Cv("varyColors",0),
            Enumerable.Range(1,table.Rows[0].Length-1).Select(i=>ChartSeries(name,table,i,line)),
            line?Cv("smooth",0):Cv("gapWidth",65),Cv("axId",1),Cv("axId",2));
        var scale=new XElement(c+"scaling",Cv("orientation","minMax"));
        var categories=new XElement(c+"catAx",Cv("axId",1),scale,Cv("delete",0),Cv("axPos","b"),
            Cv("tickLblPos","low"),Cv("crossAx",2),Cv("crosses","autoZero"),Cv("auto",1),Cv("lblAlgn","ctr"));
        var values=new XElement(c+"valAx",Cv("axId",2),scale,Cv("delete",0),Cv("axPos","l"),
            new XElement(c+"majorGridlines"),new XElement(c+"numFmt",new XAttribute("formatCode",AxisFormat(table.Rows[1][1].Kind)),
            new XAttribute("sourceLinked",0)),Cv("crossAx",1),Cv("crosses","autoZero"),Cv("crossBetween",line?"midCat":"between"));
        var heading=new XElement(c+"title",new XElement(c+"tx",new XElement(c+"rich",
            new XElement(Art+"bodyPr"),new XElement(Art+"lstStyle"),new XElement(Art+"p",
                new XElement(Art+"r",new XElement(Art+"rPr",new XAttribute("lang","zh-CN"),
                    new XAttribute("sz",1500),new XAttribute("b",1)),new XElement(Art+"t",title))))),Cv("overlay",0));
        return new XElement(c+"chartSpace",new XAttribute(XNamespace.Xmlns+"c",c.NamespaceName),
            new XAttribute(XNamespace.Xmlns+"a",Art.NamespaceName),Cv("lang","zh-CN"),
            new XElement(c+"chart",heading,new XElement(c+"plotArea",new XElement(c+"layout"),plot,categories,values),
                new XElement(c+"legend",Cv("legendPos","b"),Cv("overlay",0)),Cv("plotVisOnly",1),Cv("dispBlanksAs","gap")));
    }
    static XElement ChartDrawing(ZipArchive z,XElement types,string title,Table table,string name){
        const string chart="xl/charts/chart1.xml",drawing="xl/drawings/drawing1.xml";
        types.Add(Type(chart,"drawingml.chart"),Type(drawing,"drawing"));
        Part(z,chart,ChartPart(title,name,table));
        Part(z,"xl/worksheets/_rels/sheet1.xml.rels",new XElement(Rel+"Relationships",Link("d1","drawing","../drawings/drawing1.xml")));
        Part(z,"xl/drawings/_rels/drawing1.xml.rels",new XElement(Rel+"Relationships",Link("ch1","chart","../charts/chart1.xml")));
        XNamespace d=Anchor;
        var frame=new XElement(d+"graphicFrame",new XAttribute("macro",""),
            new XElement(d+"nvGraphicFramePr",new XElement(d+"cNvPr",new XAttribute("id",2),new XAttribute("name","图表 1")),
                new XElement(d+"cNvGraphicFramePr")),
            new XElement(d+"xfrm",new XElement(Art+"off",new XAttribute("x",0),new XAttribute("y",0)),
                new XElement(Art+"ext",new XAttribute("cx",0),new XAttribute("cy",0))),
            new XElement(Art+"graphic",new XElement(Art+"graphicData",new XAttribute("uri",ChartNs.NamespaceName),
                new XElement(ChartNs+"chart",new XAttribute(R+"id","ch1")))));
        Part(z,drawing,new XElement(d+"wsDr",new XAttribute(XNamespace.Xmlns+"xdr",d.NamespaceName),
            new XAttribute(XNamespace.Xmlns+"a",Art.NamespaceName),new XAttribute(XNamespace.Xmlns+"c",ChartNs.NamespaceName),
            new XAttribute(XNamespace.Xmlns+"r",R.NamespaceName),
            new XElement(d+"oneCellAnchor",new XElement(d+"from",new XElement(d+"col",table.Rows[0].Length+1),
                new XElement(d+"colOff",0),new XElement(d+"row",0),new XElement(d+"rowOff",0)),
                new XElement(d+"ext",new XAttribute("cx",640*9525),new XAttribute("cy",360*9525)),
                frame,new XElement(d+"clientData"))));
        return new XElement(X+"drawing",new XAttribute(R+"id","d1"));
    }
}
