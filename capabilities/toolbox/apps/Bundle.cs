using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text.RegularExpressions;

internal static partial class App {
    // The previous reader rejects the entire receipt index on an unknown
    // suffix. Keep the two indexes separate across upgrades and rollbacks.
    const string ZipIndexPrefix="\0Servant.Bundle.1\0";
    const long BundleLimit=64L*1024*1024;
    static string ReceiptScope(string scope,string format){
        return format=="zip"?ZipIndexPrefix+scope:scope;
    }
    static OutputEntry[] ListedOutputs(string scope,string format){
        if(format=="all"){
            return History(scope).Concat(History(ReceiptScope(scope,"zip")))
                .OrderByDescending(r=>r.Created).Take(HistoryLimit).ToArray();
        }
        return History(ReceiptScope(scope,format)).Where(r=>r.Format==format).ToArray();
    }
    static OutputEntry[] BundleSelection(string scope,string arg){
        if(String.IsNullOrEmpty(arg)||arg.Length>128)
            throw new InvalidDataException("请提供 2 至 8 个成果编号。");
        var ids=arg.Split(new[]{',','，'}).Select(s=>s.Trim().ToLowerInvariant()).ToArray();
        if(ids.Length<2||ids.Length>8||ids.Any(id=>!Regex.IsMatch(id,@"\A[a-f0-9]{10}\z"))||
           ids.Distinct().Count()!=ids.Length)
            throw new InvalidDataException("需要 2 至 8 个不同的十位编号，用逗号分开。不能加入已有资料包。");
        var rows=History(scope).ToDictionary(r=>r.Id);
        if(ids.Any(id=>!rows.ContainsKey(id)))
            throw new InvalidDataException("请确认所有编号都属于当前范围的最近成果。");
        var selected=ids.Select(id=>rows[id]).ToArray();
        if(selected.Sum(r=>r.Size)>BundleLimit)
            throw new InvalidDataException("资料包原文件合计不能超过 64 MiB。请分批选择。");
        return selected;
    }

    static string SaveBundle(string scope,OutputEntry[] selected){
        // Revalidate the exact preview after user confirmation. Only accept
        // IDs. Neither source paths nor archive entry names come from input.
        var rows=BundleSelection(scope,String.Join(",",selected.Select(r=>r.Id)));
        for(int i=0;i<rows.Length;i++){
            if(rows[i].Name!=selected[i].Name||rows[i].Size!=selected[i].Size||
               rows[i].Digest!=selected[i].Digest)throw new InvalidDataException("成果记录已变动。");
        }
        string directory=OutputFolder(scope,false);
        if(directory==null)throw new InvalidDataException("找不到当前范围的成果目录。");
        var files=new List<FileStream>();
        try{
            // Deny writers and deletion for all inputs through the commit.
            // A bad input must leave neither an archive nor a receipt.
            foreach(var row in rows){
                try{
                    var input=SingleFile(Path.Combine(directory,row.Name),FileShare.Read);
                    files.Add(input);
                    if(input.Length!=row.Size||FileDigest(input)!=row.Digest)
                        throw new InvalidDataException();
                    input.Position=0;
                }catch(Exception){
                    throw new InvalidDataException("无法核对成果 "+row.Id+"，未生成资料包。");
                }
            }
            var path=Save(scope,".zip",stream=>{
                using(var zip=new ZipArchive(stream,ZipArchiveMode.Create,true)){
                    for(int i=0;i<rows.Length;i++){
                        var name=(i+1).ToString("D2",CultureInfo.InvariantCulture)+"-"+rows[i].Id+"."+rows[i].Format;
                        using(var output=zip.CreateEntry(name,CompressionLevel.NoCompression).Open()){
                            files[i].CopyTo(output);
                            if(files[i].Position!=rows[i].Size)throw new InvalidDataException("读取成果不完整。");
                        }
                    }
                }
            });
            var id="z"+Path.GetFileNameWithoutExtension(path).Substring(16);
            ReplyData=new {path=path,format="zip",bytes=new FileInfo(path).Length,
                id=HistoryWarning==""?id:null,items=rows.Select(r=>new {id=r.Id,format=r.Format,bytes=r.Size,sha256=r.Digest}).ToArray()};
            return "已生成资料包"+(HistoryWarning==""?" "+id:"")+" · "+rows.Length+
                " 份完整原件副本，未加密，未发送。\n"+path;
        }finally{
            foreach(var file in files)file.Dispose();
        }
    }
    sealed class PackedItem {
        public string id {get;set;}
        public string format {get;set;}
        public long bytes {get;set;}
    }
    // The file digest covers the ZIP directory. Only inspect the directory on
    // that verified handle. Do not open members, extract, or look up originals.
    static PackedItem[] BundleDirectory(string scope,OutputEntry row,out string path){
        if(row.Format!="zip")throw new InvalidDataException("请先选择资料包。");
        using(var input=OpenVerified(scope,row)){
            path=input.Name;
            using(var zip=new ZipArchive(input,ZipArchiveMode.Read,true)){
                if(zip.Entries.Count<2||zip.Entries.Count>8)
                    throw new InvalidDataException("资料包记录数异常。");
                var items=new List<PackedItem>();
                long remaining=BundleLimit;
                foreach(var member in zip.Entries){
                    var prefix=(items.Count+1).ToString("D2",CultureInfo.InvariantCulture)+"-";
                    var match=Regex.Match(member.FullName,@"\A"+prefix+@"([a-f0-9]{10})\.(docx|xlsx|png|avi)\z");
                    if(!match.Success||member.Length<1||member.Length>remaining||
                        items.Any(i=>i.id==match.Groups[1].Value))
                        throw new InvalidDataException("资料包目录异常。");
                    remaining-=member.Length;
                    items.Add(new PackedItem{id=match.Groups[1].Value,format=match.Groups[2].Value,bytes=member.Length});
                }
                return items.ToArray();
            }
        }
    }
    static string LocateBundle(string scope,OutputEntry row){
        string path;
        var items=BundleDirectory(scope,row,out path);
        ReplyData=new {path=path,format="zip",bytes=row.Size,sha256=row.Digest,id=row.Id,items=items};
        var lines=items.Select((i,n)=>(n+1)+". "+i.id+"    "+Description(i.format)+"    "+SizeLabel(i.bytes));
        return "已核对 资料包 "+row.Id+" · "+items.Length+" 份完整副本，未加密\n"+String.Join("\n",lines)+"\n"+path;
    }
}
