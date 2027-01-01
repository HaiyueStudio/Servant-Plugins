using System;
using System.IO;
using System.IO.Compression;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using System.Xml.Linq;

internal static partial class App {
    sealed class Section {
        internal string Style,Text;
        internal List<string[]> Grid;
        internal GuidePhoto Picture;
        internal Section(string style,string text){Style=style;Text=text;}
    }
    static List<Section> Outline(string op,string title,string body){
        var paragraphs=new List<Section>{new Section("Title",title)};
        if(op=="weekly"||op=="minutes"){
            string[] names=op=="weekly"?new[]{"本周进展","下周计划","风险与支持"}:new[]{"会议决议","行动项","待确认"};
            string[] sections=body.Split('|','｜');
            if(sections.Length!=3||sections.Any(String.IsNullOrWhiteSpace))
                throw new InvalidDataException("标题后需要三个部分，用 | 分开。"+String.Join(" / ",names));
            for(int i=0;i<3;i++){
                paragraphs.Add(new Section("Heading1",names[i]));
                foreach(string line in sections[i].Trim().Split('\n')){
                    if(String.IsNullOrWhiteSpace(line))continue;
                    string text=line.Trim();
                    if(i==1&&!text.StartsWith("- "))text="- [ ] "+text;
                    paragraphs.Add(ReportLine(text));
                }
            }
        }else{
            string[] lines=body.Split('\n');
            for(int i=0;i<lines.Length;i++){
                if(i+1<lines.Length&&TableLine(lines[i])&&TableLine(lines[i+1])&&
                    RowValues(lines[i+1]).All(x=>Regex.IsMatch(x,@"\A:?-{3,}:?\z"))){
                    var grid=new List<string[]>{RowValues(lines[i])};
                    int columns=grid[0].Length;
                    if(columns<1||columns>8||grid[0].Any(String.IsNullOrWhiteSpace)||RowValues(lines[i+1]).Length!=columns)
                        throw new InvalidDataException("文档表格需要完整的表头和对应的分隔行，最多八列。");
                    i++;
                    while(i+1<lines.Length&&TableLine(lines[i+1])){
                        var values=RowValues(lines[++i]);
                        if(values.Length!=columns)throw new InvalidDataException("文档表格第 "+(i+1)+" 行列数与表头不符。");
                        grid.Add(values);
                        if(grid.Count>200)throw new InvalidDataException("文档表格最多 200 行。");
                    }
                    if(grid.Count<2)throw new InvalidDataException("表头后需要至少一行内容。");
                    paragraphs.Add(new Section("Table",""){Grid=grid});
                }else paragraphs.Add(ReportLine(lines[i]));
            }
        }
        if(paragraphs.Count>2000)throw new InvalidDataException("请将文档控制在 2000 段以内。");
        return paragraphs;
    }
    static bool TableLine(string line){
        line=line.Trim();
        return line.Length>2&&line[0]=='|'&&line.Last()=='|';
    }
    static string[] RowValues(string line){
        line=line.Trim();
        return line.Substring(1,line.Length-2).Split('|').Select(s=>s.Trim()).ToArray();
    }
    static Section ReportLine(string text){
        if(text.StartsWith("### "))return new Section("Heading2",text.Substring(4));
        if(text.StartsWith("## "))return new Section("Heading1",text.Substring(3));
        if(text.StartsWith("- [ ] "))return new Section("Task","☐  "+text.Substring(6));
        if(text.StartsWith("- [x] ",StringComparison.OrdinalIgnoreCase))return new Section("Done","☑  "+text.Substring(6));
        if(text.StartsWith("- "))return new Section("Item","•  "+text.Substring(2));
        return new Section("Normal",text);
    }
    static XElement Val(string tag,object v){
        return new XElement(W+tag,new XAttribute(W+"val",v));
    }
    static XElement ReportStyle(string key,string name,int size,string color,bool bold,int before,int after){
        bool header=key=="Title"||key.StartsWith("Heading");
        bool item=key=="Task"||key=="Done"||key=="Item";
        var style=new XElement(W+"style",new XAttribute(W+"type","paragraph"),new XAttribute(W+"styleId",key),
            Val("name",name),key!="Normal"?Val("basedOn","Normal"):null,Val("next","Normal"),new XElement(W+"qFormat"),
            new XElement(W+"pPr",header?new XElement(W+"keepNext"):null,
                header?new XElement(W+"keepLines"):null,
                key=="Title"?new XElement(W+"pBdr",new XElement(W+"bottom",new XAttribute(W+"val","single"),
                    new XAttribute(W+"sz",13),new XAttribute(W+"space",8),new XAttribute(W+"color","128479"))):null,
                new XElement(W+"spacing",new XAttribute(W+"before",before),new XAttribute(W+"after",after),
                    new XAttribute(W+"line",320),new XAttribute(W+"lineRule","auto")),
                item?new XElement(W+"ind",new XAttribute(W+"left",380),new XAttribute(W+"hanging",300)):null,
                key.StartsWith("Heading")?Val("outlineLvl",key=="Heading1"?0:1):null),
            new XElement(W+"rPr",new XElement(W+"rFonts",new XAttribute(W+"ascii","Calibri"),
                new XAttribute(W+"hAnsi","Calibri"),new XAttribute(W+"eastAsia","Microsoft YaHei")),
                bold?new XElement(W+"b"):null,Val("color",color),Val("sz",size)));
        if(key=="Normal")style.SetAttributeValue(W+"default","1");
        return style;
    }
    static XElement ReportParagraph(string style,string text){
        var p=new XElement(W+"p",new XElement(W+"pPr",Val("pStyle",style)));
        var pieces=text.Split(new[]{"**"},StringSplitOptions.None);
        if(pieces.Length%2==0)pieces=new[]{text};
        for(int i=0;i<pieces.Length;i++){
            p.Add(new XElement(W+"r",i%2==1&&!style.StartsWith("Heading")&&style!="Title"&&style!="TableHead"?
                new XElement(W+"rPr",new XElement(W+"b")):null,
                new XElement(W+"t",new XAttribute(XNamespace.Xml+"space","preserve"),pieces[i])));
        }
        return p;
    }
    static XElement ReportGrid(List<string[]> rows){
        int width=9026/rows[0].Length;
        return new XElement(W+"tbl",
            new XElement(W+"tblPr",new XElement(W+"tblW",new XAttribute(W+"w",9026),new XAttribute(W+"type","dxa")),
                new XElement(W+"tblLayout",new XAttribute(W+"type","fixed")),
                new XElement(W+"tblCellMar",new[]{"top","left","bottom","right"}.Select(side=>new XElement(W+side,
                    new XAttribute(W+"w",100),new XAttribute(W+"type","dxa"))))),
            new XElement(W+"tblGrid",rows[0].Select(v=>new XElement(W+"gridCol",new XAttribute(W+"w",width)))),
            rows.Select((row,i)=>new XElement(W+"tr",new XElement(W+"trPr",new XElement(W+"cantSplit"),i==0?new XElement(W+"tblHeader"):null),
                row.Select(v=>new XElement(W+"tc",new XElement(W+"tcPr",
                    new XElement(W+"tcW",new XAttribute(W+"w",width),new XAttribute(W+"type","dxa")),
                    new XElement(W+"shd",new XAttribute(W+"val","clear"),new XAttribute(W+"fill",i==0?"11645E":i%2==0?"E3EDF1":"F4F8FA"))),
                    ReportParagraph(i==0?"TableHead":"TableText",v))))));
    }
    static void Report(ZipArchive z,XElement types,List<Section> paragraphs){
        types.Add(Type("word/styles.xml","wordprocessingml.styles"),Type("word/footer1.xml","wordprocessingml.footer"));
        var links=new XElement(Rel+"Relationships",Link("style","styles","styles.xml"),Link("foot","footer","footer1.xml"));
        if(paragraphs.Any(p=>p.Picture!=null))
            types.Add(new XElement(CT+"Default",new XAttribute("Extension","png"),new XAttribute("ContentType","image/png")));
        var blocks=new List<XElement>();
        int index=0;
        foreach(var p in paragraphs){
            if(p.Picture!=null)blocks.Add(EmbedPhoto(z,links,p.Picture,++index));
            else if(p.Grid!=null)blocks.Add(ReportGrid(p.Grid));
            else blocks.Add(ReportParagraph(p.Style,p.Text));
        }
        Part(z,"word/_rels/document.xml.rels",links);
        Part(z,"word/styles.xml",new XElement(W+"styles",
            ReportStyle("Normal","Normal",22,"21374C",false,0,140),
            ReportStyle("Title","Title",40,"114C50",true,0,360),
            ReportStyle("Heading1","heading 1",29,"0F6D64",true,240,110),
            ReportStyle("Heading2","heading 2",24,"204D69",true,180,90),
            ReportStyle("Task","Action",22,"21374C",false,0,80),
            ReportStyle("Done","Checked",22,"126D62",false,0,80),
            ReportStyle("Item","Bullet",22,"21374C",false,0,80),
            ReportStyle("TableHead","Column heading",21,"FFFFFF",true,0,0),
            ReportStyle("TableText","Cell text",21,"21374C",false,0,0)));
        Part(z,"word/footer1.xml",new XElement(W+"ftr",new XElement(W+"p",
            new XElement(W+"pPr",Val("jc","right")),new XElement(W+"fldSimple",new XAttribute(W+"instr","PAGE"),
                new XElement(W+"r",new XElement(W+"t","1"))))));
        var section=new XElement(W+"sectPr",
            new XElement(W+"footerReference",new XAttribute(W+"type","default"),new XAttribute(R+"id","foot")),
            new XElement(W+"pgSz",new XAttribute(W+"w",11906),new XAttribute(W+"h",16838)),
            new XElement(W+"pgMar",new[]{"top","right","bottom","left","header","footer","gutter"}.Select((s,i)=>
                new XAttribute(W+s,i<4?1440:i<6?720:0))));
        Part(z,"word/document.xml",new XElement(W+"document",new XAttribute(XNamespace.Xmlns+"w",W),
            new XElement(W+"body",blocks,section)));
    }
}
