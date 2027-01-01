using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Xml;
using System.Xml.Linq;

internal static partial class App {
    // Files only enter this path via the standalone picker. The command line accepts a grant, never a path.
    internal sealed class Revision {
        public string Source,Hash,Action,Find,Value;
        public long Until;
    }
    static byte[] ReadSource(string path){
        if(String.IsNullOrWhiteSpace(path)||!Regex.IsMatch(path,@"^[a-zA-Z]:\\")||path.IndexOf(':',2)>=0||
           new DriveInfo(Path.GetPathRoot(path)).DriveType!=DriveType.Fixed)
            throw new InvalidDataException("请选择本地固定盘上的文件。");
        var info=new FileInfo(path);
        for(FileSystemInfo item=info;item!=null;item=item is FileInfo?info.Directory:((DirectoryInfo)item).Parent)
            if((item.Attributes&FileAttributes.ReparsePoint)!=0)throw new InvalidDataException("不支持链接或重解析点。");
        using(var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Read)){
            if(f.Length<1||f.Length>4*1024*1024)throw new InvalidDataException("原始文件必须小于或等于 4 MiB。");
            return new BinaryReader(f).ReadBytes((int)f.Length);
        }
    }
    static string Fingerprint(byte[] bytes){
        using(var digest=SHA256.Create())return Convert.ToBase64String(digest.ComputeHash(bytes));
    }
    static XElement XmlPart(byte[] body){
        var options=new XmlReaderSettings{DtdProcessing=DtdProcessing.Prohibit,XmlResolver=null,MaxCharactersInDocument=4000000};
        using(var reader=XmlReader.Create(new MemoryStream(body),options)){
            int nodes=0;
            while(reader.Read())if(reader.Depth>64||++nodes>140000)throw new InvalidDataException("XML 结构过于复杂。");
        }
        using(var reader=XmlReader.Create(new MemoryStream(body),options))
            return XElement.Load(reader,LoadOptions.PreserveWhitespace);
    }
    static Dictionary<string,byte[]> ReadPackage(byte[] file){
        var parts=new Dictionary<string,byte[]>(StringComparer.OrdinalIgnoreCase);
        using(var archive=new ZipArchive(new MemoryStream(file),ZipArchiveMode.Read)){
            long remaining=12*1024*1024;
            if(archive.Entries.Count>160)throw new InvalidDataException("文件包含过多部件。");
            foreach(var item in archive.Entries){
                string path=item.FullName;
                if(!Regex.IsMatch(path,@"\A[a-zA-Z0-9_\[\]./-]+\z")||path.Contains("..")||path.StartsWith("/")||
                   path.Contains("//")||parts.ContainsKey(path)||item.Length>remaining)
                    throw new InvalidDataException("不支持的压缩包结构或大小。");
                if(path.EndsWith("/"))continue;
                string suffix=Path.GetExtension(path).ToLowerInvariant();
                if(!new[]{".xml",".rels",".png",".jpeg",".jpg"}.Contains(suffix)||
                   Regex.IsMatch(path,@"signature|activeX|/embeddings/|/externalLinks/|/connections\.|vbaProject|/webExtensions/",RegexOptions.IgnoreCase))
                    throw new InvalidDataException("不支持嵌入对象、签名、宏或外部数据。");
                byte[] bytes;
                using(var source=item.Open()){
                    bytes=new BinaryReader(source).ReadBytes((int)item.Length);
                    if(bytes.Length!=item.Length||source.ReadByte()!=-1)throw new InvalidDataException("压缩条目长度异常。");
                }
                remaining-=bytes.Length;
                if(suffix==".xml"||suffix==".rels"){
                    var xml=XmlPart(bytes);
                    if(suffix==".rels"&&xml.Elements().Any(link=>
                        !String.Equals((string)link.Attribute("TargetMode")??"Internal","Internal",StringComparison.OrdinalIgnoreCase)||
                        Regex.IsMatch((string)link.Attribute("Target")??"",@":|\\|^//")))
                        throw new InvalidDataException("含外部链接，无法处理。");
                    if(path=="[Content_Types].xml"&&xml.Elements().Any(n=>
                        Regex.IsMatch((string)n.Attribute("ContentType")??"","macroEnabled|vbaProject|activex|digital-signature",RegexOptions.IgnoreCase)))
                        throw new InvalidDataException("不支持活动内容或签名。");
                    if(path.StartsWith("word/")&&xml.Descendants().Any(n=>
                        n.Name==W+"documentProtection"||n.Name==W+"altChunk"||n.Name==W+"trackRevisions"||
                        n.Name==W+"instrText"||n.Name==W+"ins"||n.Name==W+"del"||
                        (n.Name==W+"fldSimple"&&((string)n.Attribute(W+"instr")??"").Trim()!="PAGE")))
                        throw new InvalidDataException("暂不处理带保护、修订或复杂域的文档。");
                }
                parts.Add(path,bytes);
            }
        }
        if(!parts.ContainsKey("[Content_Types].xml")||!parts.ContainsKey("_rels/.rels"))
            throw new InvalidDataException("不是受支持的 Office 文件。");
        return parts;
    }
    static void UpdateWord(XElement doc,Revision plan){
        var body=doc.Element(W+"body");
        if(doc.Name!=W+"document"||body==null)throw new InvalidDataException("未找到 Word 正文。");
        if(plan.Action=="append"){
            var paragraphs=plan.Value.Split('\n').Select(line=>new XElement(W+"p",new XElement(W+"r",
                new XElement(W+"t",new XAttribute(XNamespace.Xml+"space","preserve"),line)))).ToArray();
            var end=body.Element(W+"sectPr");
            if(end!=null)end.AddBeforeSelf(paragraphs);else body.Add(paragraphs);
            return;
        }
        if(plan.Action!="replace"||String.IsNullOrWhiteSpace(plan.Find)||plan.Value.Contains("\n"))
            throw new InvalidDataException("请输入查找内容和单行替换文本。");
        // Preserve run formatting around a unique contiguous match, even if Word split it into runs.
        int matches=0;
        foreach(var para in body.Descendants(W+"p")){
            var runs=para.Elements(W+"r").ToArray();
            var texts=runs.SelectMany(r=>r.Elements(W+"t")).ToArray();
            string line=String.Concat(texts.Select(t=>t.Value));
            int at=line.IndexOf(plan.Find,StringComparison.Ordinal);
            if(at<0)continue;
            if(++matches>1||line.IndexOf(plan.Find,at+1,StringComparison.Ordinal)>=0)
                throw new InvalidDataException("有多处匹配，请提供更长且唯一的文本。");
            if(para.Elements().Any(n=>n.Name!=W+"r"&&n.Name!=W+"pPr")||
               runs.Any(r=>r.Elements().Any(n=>n.Name!=W+"t"&&n.Name!=W+"rPr")))
                throw new InvalidDataException("目标段落含复杂元素。");
            int offset=0;
            foreach(var t in texts){
                string original=t.Value;
                int end=offset+original.Length;
                if(end>at&&offset<at+plan.Find.Length&&original.Length>0){
                    t.Value=original.Substring(0,Math.Max(0,at-offset))+
                        (offset<=at?plan.Value:"")+original.Substring(Math.Min(original.Length,at+plan.Find.Length-offset));
                    t.SetAttributeValue(XNamespace.Xml+"space","preserve");
                }
                offset=end;
            }
        }
        if(matches!=1)throw new InvalidDataException("未找到唯一的正文文本。");
    }
    static void UpdateSheet(Dictionary<string,byte[]> parts,XElement sheet,Revision plan){
        var book=XmlPart(parts["xl/workbook.xml"]);
        var pages=book.Descendants(X+"sheet").ToList();
        if(book.Name!=X+"workbook"||sheet.Name!=X+"worksheet"||
           book.Descendants(X+"definedName").Any(n=>(string)n.Attribute("name")!="_xlnm._FilterDatabase")||
           pages.Count!=1||((string)pages[0].Attribute("state")??"visible")!="visible"||
           book.Elements(X+"workbookProtection").Any(v=>v.HasAttributes||v.HasElements)||sheet.Element(X+"sheetProtection")!=null||
           sheet.Descendants(X+"f").Any()||sheet.Descendants(X+"mergeCell").Any()||
           sheet.Descendants(X+"dataValidations").Any()||sheet.Descendants(X+"tableParts").Any()||
           parts.Keys.Count(k=>k.StartsWith("xl/worksheets/")&&k.EndsWith(".xml"))!=1)
            throw new InvalidDataException("仅支持单页、无公式、无保护且未合并的普通工作表。");
        string address=plan.Find.Trim().ToUpperInvariant();
        if(!Regex.IsMatch(address,@"\A[A-Z]{1,3}[1-9][0-9]{0,6}\z"))throw new InvalidDataException("单元格地址应为 B2 这样的格式。");
        var cells=sheet.Descendants(X+"c").Where(c=>(string)c.Attribute("r")==address).ToList();
        if(cells.Count!=1)throw new InvalidDataException("只能修改已存在的单元格。");
        var cell=cells[0];
        if(cell.AncestorsAndSelf().Any(r=>(bool?)r.Attribute("hidden")==true)||sheet.Descendants(X+"col").Any(c=>(bool?)c.Attribute("hidden")==true))
            throw new InvalidDataException("暂不处理隐藏的行列。");
        if(plan.Action!="text"&&plan.Action!="number")throw new InvalidDataException("请选择写入类型。");
        Entry value=ParseEntry(plan.Value,plan.Action=="text"?FormatKind.Text:FormatKind.Number,address);
        var newCell=SheetCell(0,1,value,0);
        cell.SetAttributeValue("t",(string)newCell.Attribute("t"));
        cell.ReplaceNodes(newCell.Nodes());
    }
    static byte[] Revise(Revision plan,byte[] original){
        if(String.IsNullOrWhiteSpace(plan.Value)||plan.Value.Length>4096||plan.Find.Length>512)
            throw new InvalidDataException("新内容需为 1–4096 字，查找内容不超过 512 字。");
        XmlConvert.VerifyXmlChars(plan.Value);
        bool sheet=Path.GetExtension(plan.Source).Equals(".xlsx",StringComparison.OrdinalIgnoreCase);
        if(!sheet&&!Path.GetExtension(plan.Source).Equals(".docx",StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException("仅接收 DOCX 或 XLSX 文件。");
        var parts=ReadPackage(original);
        string key=sheet?"xl/worksheets/sheet1.xml":"word/document.xml";
        if(!parts.ContainsKey(key))throw new InvalidDataException("未找到对应的正文或工作表。");
        var root=XmlPart(parts[key]);
        string main=sheet?"xl/workbook.xml":key;
        string kind=sheet?"spreadsheetml.sheet.main":"wordprocessingml.document.main";
        var types=XmlPart(parts["[Content_Types].xml"]);
        if(!types.Elements(CT+"Override").Any(n=>(string)n.Attribute("PartName")=="/"+main&&
            (string)n.Attribute("ContentType")=="application/vnd.openxmlformats-officedocument."+kind+"+xml"))
            throw new InvalidDataException("文件扩展名与内部文档类型不一致。");
        if(sheet)UpdateSheet(parts,root,plan);else UpdateWord(root,plan);
        using(var result=new MemoryStream()){
            using(var archive=new ZipArchive(result,ZipArchiveMode.Create,true)){
                foreach(var item in parts){
                    if(String.Equals(item.Key,key,StringComparison.OrdinalIgnoreCase))Part(archive,item.Key,root);
                    else using(var dest=archive.CreateEntry(item.Key).Open())dest.Write(item.Value,0,item.Value.Length);
                }
            }
            return result.ToArray();
        }
    }
    internal static Revision Review(string path,string action,string find,string value){
        byte[] original=ReadSource(path);
        var plan=new Revision{Source=path,Action=action,Find=find,Value=value.Replace("\r\n","\n").Replace('\r','\n'),
            Until=DateTime.UtcNow.AddMinutes(2).Ticks,Hash=Fingerprint(original)};
        Revise(plan,original);
        return plan;
    }
    static string ApplyRevision(Revision plan,string scope){
        if(plan.Until<DateTime.UtcNow.Ticks)throw new InvalidDataException("操作已过期，请重新授权。");
        byte[] original=ReadSource(plan.Source);
        if(Fingerprint(original)!=plan.Hash)throw new InvalidDataException("来源文件已变化，请重新确认。");
        byte[] bytes=Revise(plan,original);
        string dest=Save(scope,Path.GetExtension(plan.Source).ToLowerInvariant(),s=>s.Write(bytes,0,bytes.Length));
        return "已另存副本 "+dest;
    }
}
