using System;
using System.IO;
using System.IO.Compression;
using System.Diagnostics;
using System.Linq;
using System.Xml.Linq;
using System.Windows.Forms;
using System.Globalization;
using System.Collections.Generic;

internal static partial class App {
    static XNamespace W="http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    static XNamespace X="http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    static XNamespace R="http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    static XNamespace Rel="http://schemas.openxmlformats.org/package/2006/relationships";
    static XNamespace CT="http://schemas.openxmlformats.org/package/2006/content-types";
    static XElement Link(string id,string kind,string target){
        return new XElement(Rel+"Relationship",new XAttribute("Id",id),new XAttribute("Type",R.NamespaceName+"/"+kind),new XAttribute("Target",target));
    }
    static XElement Type(string file,string type){
        return new XElement(CT+"Override",new XAttribute("PartName","/"+file),new XAttribute("ContentType","application/vnd.openxmlformats-officedocument."+type+"+xml"));
    }
    static void Part(ZipArchive zip,string name,XElement xml){
        using(var dst=zip.CreateEntry(name).Open())xml.Save(dst,SaveOptions.DisableFormatting);
    }
    static XElement Paragraph(string text,int size,string color,bool bold){
        return new XElement(W+"p",new XElement(W+"pPr",new XElement(W+"spacing",new XAttribute(W+"after",160))),
            new XElement(W+"r",new XElement(W+"rPr",new XElement(W+"rFonts",new XAttribute(W+"ascii","Calibri"),new XAttribute(W+"eastAsia","Microsoft YaHei")),
                bold?new XElement(W+"b"):null,new XElement(W+"color",new XAttribute(W+"val",color)),new XElement(W+"sz",new XAttribute(W+"val",size))),
                new XElement(W+"t",new XAttribute(XNamespace.Xml+"space","preserve"),text)));
    }
    static XElement Cell(int index,int row,string value){
        var c=new XElement(X+"c",new XAttribute("r",((char)('A'+index)).ToString()+row));
        decimal d;
        if(row>1 && value.Length<=15 && (value=="0"||value.StartsWith("0.")||!value.StartsWith("0")) && Decimal.TryParse(value,NumberStyles.AllowDecimalPoint|NumberStyles.AllowLeadingSign,CultureInfo.InvariantCulture,out d)){
            c.Add(new XElement(X+"v",d));
        }else{
            c.Add(new XAttribute("t","inlineStr"),new XElement(X+"is",new XElement(X+"t",new XAttribute(XNamespace.Xml+"space","preserve"),value)));
        }
        if(row==1)c.SetAttributeValue("s",1);
        return c;
    }
    static void Spreadsheet(ZipArchive z,XElement types,string title,string body){
        var rows=body.Split(new[]{'\n',';','；'},StringSplitOptions.RemoveEmptyEntries)
            .Select(line=>line.Split(',','，','\t').Select(c=>c.Trim()).ToArray()).ToArray();
        if(rows.Length<2||rows.Length>1000||rows[0].Length>26||rows.Any(r=>r.Length!=rows[0].Length||r.Any(v=>v.Length>4096)))
            throw new InvalidDataException("需要表头和至少一行数据，每行列数相同，最多 26 列、1000 行。");
        types.Add(Type("xl/worksheets/sheet1.xml","spreadsheetml.worksheet"),Type("xl/styles.xml","spreadsheetml.styles"));
        string name=new string(title.Where(c=>!":\\/?*[]'".Contains(c)&&!Char.IsControl(c)).Take(31).ToArray()).Trim();
        if(name.Length==0)name="数据";
        Part(z,"xl/workbook.xml",new XElement(X+"workbook",new XElement(X+"sheets",new XElement(X+"sheet",new XAttribute("name",name),new XAttribute("sheetId",1),new XAttribute(R+"id","s1")))));
        Part(z,"xl/_rels/workbook.xml.rels",new XElement(Rel+"Relationships",Link("s1","worksheet","worksheets/sheet1.xml"),Link("s2","styles","styles.xml")));
        Part(z,"xl/styles.xml",XElement.Parse(@"<styleSheet xmlns='http://schemas.openxmlformats.org/spreadsheetml/2006/main'>
        <fonts count='2'><font><sz val='11'/><name val='Calibri'/></font><font><b/><color rgb='FFFFFFFF'/><sz val='11'/><name val='Calibri'/></font></fonts>
        <fills count='3'><fill><patternFill patternType='none'/></fill><fill><patternFill patternType='gray125'/></fill><fill><patternFill patternType='solid'><fgColor rgb='FF107868'/></patternFill></fill></fills>
        <borders count='1'><border/></borders><cellStyleXfs count='1'><xf numFmtId='0' fontId='0' fillId='0' borderId='0'/></cellStyleXfs>
        <cellXfs count='2'><xf numFmtId='0' fontId='0' fillId='0' borderId='0' xfId='0'/><xf numFmtId='0' fontId='1' fillId='2' borderId='0' xfId='0' applyFill='1' applyFont='1'/></cellXfs>
        <cellStyles count='1'><cellStyle name='Normal' xfId='0' builtinId='0'/></cellStyles></styleSheet>"));
        Part(z,"xl/worksheets/sheet1.xml",new XElement(X+"worksheet",
            new XElement(X+"sheetViews",new XElement(X+"sheetView",new XAttribute("workbookViewId",0),new XElement(X+"pane",new XAttribute("state","frozen"),new XAttribute("ySplit",1),new XAttribute("topLeftCell","A2")))),
            new XElement(X+"cols",Enumerable.Range(1,rows[0].Length).Select(i=>new XElement(X+"col",new XAttribute("min",i),new XAttribute("max",i),new XAttribute("width",Math.Min(60,Math.Max(14,rows.Max(r=>r[i-1].Length)*2+4))),new XAttribute("customWidth",1)))),
            new XElement(X+"sheetData",rows.Select((row,i)=>new XElement(X+"row",new XAttribute("r",i+1),row.Select((v,j)=>Cell(j,i+1,v))))),
            new XElement(X+"autoFilter",new XAttribute("ref","A1:"+((char)('A'+rows[0].Length-1)).ToString()+rows.Length))));
    }
    static string Perform(string op,string arg,string scope){
        if(op!="sheet"&&op!="document")throw new InvalidDataException("未知操作");
        bool sheet=op=="sheet";
        var pieces=arg.Split(new[]{'|','｜'},2);
        if(pieces.Length!=2||pieces.Any(String.IsNullOrWhiteSpace)||pieces[0].Length>128)throw new InvalidDataException("请用 标题 | 内容");
        string title=pieces[0].Trim(),body=pieces[1].Replace("\r","").Trim();
        string path=Save(scope,sheet?".xlsx":".docx",stream=>{
            using(var z=new ZipArchive(stream,ZipArchiveMode.Create,true)){
                string target=sheet?"xl/workbook.xml":"word/document.xml";
                var types=new XElement(CT+"Types",new XElement(CT+"Default",new XAttribute("Extension","rels"),new XAttribute("ContentType","application/vnd.openxmlformats-package.relationships+xml")),
                    Type(target,sheet?"spreadsheetml.sheet.main":"wordprocessingml.document.main"));
                Part(z,"_rels/.rels",new XElement(Rel+"Relationships",Link("doc","officeDocument",target)));
                if(sheet)Spreadsheet(z,types,title,body);
                else Part(z,target,new XElement(W+"document",new XAttribute(XNamespace.Xmlns+"w",W),new XElement(W+"body",Paragraph(title,36,"126D62",true),
                    body.Split('\n').Select(line=>line.StartsWith("## ")?Paragraph(line.Substring(3),27,"1B5165",true):Paragraph(line,22,"233747",false)))));
                Part(z,"[Content_Types].xml",types);
            }
        });
        return "已生成 "+path;
    }
    static Form Desktop(){
        var f=Panel("文档与表格",492);
        var kind=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,66,144,30,"");
        kind.Items.AddRange(new[]{"Word 文档","Excel 表格"});kind.SelectedIndex=0;
        var title=Place(f,new TextBox(),182,66,412,30,"工作记录");
        var help=Place(f,new Label(),24,109,560,28,"每行一个自然段。二级标题以 ## 开头。");
        kind.SelectedIndexChanged+=(o,e)=>help.Text=kind.SelectedIndex==0?"每行一个自然段。二级标题以 ## 开头。":"首行为表头，用逗号或制表符分列，每行列数相同。";
        var body=Place(f,new TextBox{Multiline=true,ScrollBars=ScrollBars.Vertical,AcceptsTab=true},24,139,570,222,"");
        var status=Place(f,new TextBox{ReadOnly=true,BorderStyle=BorderStyle.None},24,378,570,28,"文件仅保存在本机。");
        ButtonAt(f,"生成文件",24,421,135).Click+=(o,e)=>{
            try{status.Text=Perform(kind.SelectedIndex==0?"document":"sheet",title.Text+"|"+body.Text,"desktop");}
            catch(Exception ex){status.Text=ex.Message;}
        };
        ButtonAt(f,"打开输出目录",176,421,165).Click+=(o,e)=>{
            var dir=Path.Combine(Home,"output",ScopeKey("desktop"));
            Directory.CreateDirectory(dir);Process.Start("explorer.exe","\""+dir+"\"");
        };
        return f;
    }
}
