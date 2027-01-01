using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Xml.Linq;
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
    sealed class Draft {
        internal string Title;
        internal List<Section> Paragraphs;
        internal Table Grid;
        internal string Summary{
            get{return Grid==null?String.Format("Word · {0} 个段落 · {1} 张表格",
                Paragraphs.Count(v=>v.Grid==null),Paragraphs.Count(v=>v.Grid!=null)):"Excel · "+Grid.Summary;}
        }
    }
    static Draft Prepare(string op,string title,string body){
        if(!new[]{"document","weekly","minutes","sheet","budget","columnchart","linechart"}.Contains(op))throw new InvalidDataException("未知操作");
        title=title.Trim();
        body=body.Replace("\r\n","\n").Replace('\r','\n').Trim(' ','\n');
        if(title.Length==0||title.Length>128||title.Any(Char.IsControl)||String.IsNullOrWhiteSpace(body))
            throw new InvalidDataException("请用 标题 | 内容，标题限 128 字且不含换行。");
        if(body.Length>48000)throw new InvalidDataException("内容最多 48000 个字符。");
        System.Xml.XmlConvert.VerifyXmlChars(title);
        System.Xml.XmlConvert.VerifyXmlChars(body);
        var draft=new Draft{Title=title};
        if(op=="sheet"||op=="budget")draft.Grid=DataTableFor(body,op=="budget");
        else if(op=="columnchart"||op=="linechart")draft.Grid=DataTableFor(body,false,op);
        else draft.Paragraphs=Outline(op,title,body);
        return draft;
    }
    static string WriteDraft(Draft draft,string scope){
        bool sheet=draft.Grid!=null;
        return Save(scope,sheet?".xlsx":".docx",stream=>{
            using(var z=new ZipArchive(stream,ZipArchiveMode.Create,true)){
                string target=sheet?"xl/workbook.xml":"word/document.xml";
                var types=new XElement(CT+"Types",new XElement(CT+"Default",new XAttribute("Extension","rels"),
                    new XAttribute("ContentType","application/vnd.openxmlformats-package.relationships+xml")),
                    Type(target,sheet?"spreadsheetml.sheet.main":"wordprocessingml.document.main"));
                Part(z,"_rels/.rels",new XElement(Rel+"Relationships",Link("doc","officeDocument",target)));
                if(sheet)Spreadsheet(z,types,draft.Title,draft.Grid);
                else Report(z,types,draft.Paragraphs);
                Part(z,"[Content_Types].xml",types);
            }
        });
    }
    static string SaveChart(Draft draft,string scope){
        string path=WriteDraft(draft,scope);
        ReplyData=new {path=path,format="xlsx",bytes=new FileInfo(path).Length,
            chart=draft.Grid.Chart,series=draft.Grid.Rows[0].Length-1,categories=draft.Grid.DataRows};
        return ChartSummary(draft.Grid)+"\n已生成 "+path;
    }
    static string Perform(string op,string arg,string scope){
        if(op=="bundle"||op=="recent"||op=="locate"||op=="handoff"||op=="revokehandoff")return OutputOperation(op,arg,scope);
        if(op=="guide")return ReceiveGuide(arg,scope);
        if(op=="receivechart")return ReceiveChart(arg,scope);
        if(op=="review")return ReviewFile(arg,scope);
        if(op=="extract")return ExtractFile(arg,scope);
        if(op=="revise")return ApplyRevision(RedeemOnce<Revision>(arg,scope),scope);
        var pieces=arg.Split(new[]{'|','｜'},2);
        if(pieces.Length!=2)throw new InvalidDataException("请用 标题 | 内容");
        var draft=Prepare(op,pieces[0],pieces[1]);
        if(draft.Grid!=null&&draft.Grid.Chart!=null)return SaveChart(draft,scope);
        string path=WriteDraft(draft,scope);
        return (op=="budget"?draft.Summary+"\n":"")+"已生成 "+path;
    }
}
