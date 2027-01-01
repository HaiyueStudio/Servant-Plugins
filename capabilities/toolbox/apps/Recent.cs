using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using Microsoft.Win32.SafeHandles;

internal static partial class App {
    // Read only receipts we wrote. Never discover files by scanning an output folder.
    sealed class OutputEntry {
        public string Name {get;set;}
        public long Size {get;set;}
        public long Created {get;set;}
        public string Digest {get;set;}
        public string Gate {get;set;}
        internal string Id {get{return (Format=="zip"?"z":"")+Name.Substring(16,10);}}
        internal string Format {get{return Path.GetExtension(Name).Substring(1);}}
        internal string LocalTime {get{return new DateTime(Created,DateTimeKind.Utc).ToLocalTime().ToString("yyyy-MM-dd HH:mm:ss",CultureInfo.InvariantCulture);}}
        internal bool Valid(){
            return Name!=null && Regex.IsMatch(Name,@"\A[0-9]{8}-[0-9]{6}-[0-9a-f]{10}\.(docx|xlsx|png|avi|zip)\z")
                && Size>0 && Size<=180*1024*1024 && Created>0 && Created<=DateTime.MaxValue.Ticks
                && Digest!=null && Regex.IsMatch(Digest,@"\A[0-9A-F]{64}\z");
        }
    }
    const int HistoryLimit=64;
    static string HistoryWarning="";
    static readonly string[] Formats={"all","docx","xlsx","png","avi","zip"};
    static string Description(string fmt) {
        switch(fmt){
            case "docx":return "Word 文档";
            case "xlsx":return "Excel 表格";
            case "png":return "截图";
            case "avi":return "录屏";
            case "zip":return "资料包";
            default:return "全部";
        }
    }
    static string CheckedDirectory(string path,bool create) {
        // Reject junctions, links and redirected drives on every component,
        // including those above the scope. The destination is never user input.
        string full=Path.GetFullPath(path);
        if(!Regex.IsMatch(path,@"\A[A-Za-z]:\\") || !String.Equals(full,path,StringComparison.OrdinalIgnoreCase)
            || new DriveInfo(Path.GetPathRoot(full)).DriveType!=DriveType.Fixed)
            throw new InvalidDataException("成果目录必须位于本机固定磁盘。");
        var current=Path.GetPathRoot(full);
        foreach(var part in full.Substring(current.Length).Split('\\')){
            current=Path.Combine(current,part);
            FileAttributes attr;
            try{attr=File.GetAttributes(current);}
            catch(DirectoryNotFoundException){if(!create)return null; Directory.CreateDirectory(current);attr=File.GetAttributes(current);}
            catch(FileNotFoundException){if(!create)return null; Directory.CreateDirectory(current);attr=File.GetAttributes(current);}
            if((attr&(FileAttributes.Directory|FileAttributes.ReparsePoint))!=FileAttributes.Directory)
                throw new InvalidDataException("不支持链接或重定向的成果目录。");
        }
        return full;
    }
    static string OutputFolder(string scope,bool create){
        return CheckedDirectory(Path.Combine(Home,"output",ScopeKey(scope)),create);
    }
    static string FileDigest(Stream stream){
        using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","");
    }
    [StructLayout(LayoutKind.Sequential)]
    struct OutputFileInfo {
        public uint Attributes,CreationLow,CreationHigh,AccessLow,AccessHigh,WriteLow,WriteHigh;
        public uint Volume,SizeHigh,SizeLow,Links,IndexHigh,IndexLow;
    }
    [DllImport("kernel32.dll",EntryPoint="GetFileInformationByHandle")]
    static extern bool OutputIdentity(SafeFileHandle handle,out OutputFileInfo details);
    static FileStream SingleFile(string path,FileShare share) {
        if((File.GetAttributes(path)&(FileAttributes.ReparsePoint|FileAttributes.Directory))!=0)
            throw new InvalidDataException("不支持链接文件。");
        var stream=new FileStream(path,FileMode.Open,FileAccess.Read,share);
        OutputFileInfo info;
        if(!OutputIdentity(stream.SafeFileHandle,out info)||info.Links!=1){
            stream.Dispose();throw new InvalidDataException("文件不是独立的本地文件。");
        }
        return stream;
    }
    static byte[] HistoryKey(string scope) {return Utf8.GetBytes("Servant.Output.1\0"+scope);}
    static List<OutputEntry> History(string scope){
        var directory=CheckedDirectory(Path.Combine(Home,"recent"),false);
        if(directory==null)return new List<OutputEntry>();
        string path=Path.Combine(directory,ScopeKey(scope)+".bin");
        if(!File.Exists(path))return new List<OutputEntry>();
        try{
            using(var input=SingleFile(path,FileShare.Read|FileShare.Delete)){
                if(input.Length>131072)throw new InvalidDataException();
                byte[] sealedBytes=new BinaryReader(input).ReadBytes((int)input.Length);
                var raw=ProtectedData.Unprotect(sealedBytes,HistoryKey(scope),DataProtectionScope.CurrentUser);
                var rows=Json.Deserialize<List<OutputEntry>>(Utf8.GetString(raw));
                if(rows==null||rows.Count>HistoryLimit||rows.Any(r=>r==null||!r.Valid()
                    || (r.Format=="zip")!=scope.StartsWith(ZipIndexPrefix,StringComparison.Ordinal))
                    || rows.Select(r=>r.Id).Distinct().Count()!=rows.Count)throw new InvalidDataException();
                return rows;
            }
        }catch(Exception){throw new InvalidDataException("成果索引无法核对，未读取文件。");}
    }
    static FileStream HistoryLock(string path){
        for(int i=0;;i++){
            try{return new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.None,1,FileOptions.DeleteOnClose);}
            catch(IOException){if(i>=80)throw;System.Threading.Thread.Sleep(15);}
        }
    }
    static void RegisterOutput(string scope,OutputEntry item){
        if(!item.Valid())throw new InvalidDataException();
        UpdateHistory(scope,rows=>{
            if(rows.Any(r=>r.Id==item.Id))throw new InvalidDataException();
            rows.Insert(0,item);
            if(rows.Count>HistoryLimit)rows.RemoveAt(HistoryLimit);
        });
    }
    static void UpdateHistory(string scope,Action<List<OutputEntry>> change){
        var directory=CheckedDirectory(Path.Combine(Home,"recent"),true);
        var path=Path.Combine(directory,ScopeKey(scope)+".bin");
        using(HistoryLock(path+".lock")){
            var rows=History(scope);
            change(rows);
            byte[] bytes=ProtectedData.Protect(Utf8.GetBytes(Json.Serialize(rows)),HistoryKey(scope),DataProtectionScope.CurrentUser);
            string tmp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
            using(var file=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None))
                file.Write(bytes,0,bytes.Length);
            try{
                if(File.Exists(path))File.Replace(tmp,path,null);
                else File.Move(tmp,path);
            }finally{if(File.Exists(tmp))File.Delete(tmp);}
        }
    }
    static string Save(string scope,string extension,Action<Stream> write) {
        if(extension==null||!Formats.Skip(1).Any(f=>extension=="."+f))throw new InvalidDataException("不支持的成果格式。");
        HistoryWarning="";
        string directory=OutputFolder(scope,true);
        var item=new OutputEntry {Name=DateTime.Now.ToString("yyyyMMdd-HHmmss-",CultureInfo.InvariantCulture)
                                  +Guid.NewGuid().ToString("N").Substring(0,10)+extension};
        string dest=Path.Combine(directory,item.Name);
        var tmp=dest+".tmp";
        bool created=false;
        try{
            using(var stream=new FileStream(tmp,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None)){
                created=true;
                write(stream);
                item.Size=stream.Length;
                stream.Position=0;
                item.Digest=FileDigest(stream);
            }
            File.Move(tmp,dest);
            created=false;
            item.Created=DateTime.UtcNow.Ticks;
            try{RegisterOutput(ReceiptScope(scope,item.Format),item);}
            catch(Exception){HistoryWarning="文件已保存，未能登记到最近成果。请保留路径。\n";}
            ReplyData=new {path=dest,format=extension.TrimStart('.'),bytes=item.Size};
            return dest;
        } finally {if(created&&File.Exists(tmp))File.Delete(tmp);}
    }
    static string SizeLabel(long n){
        return n<1024?n+" B":(n<1048576?(n/1024.0).ToString("0.0")+" KB":(n/1048576.0).ToString("0.0")+" MB");
    }
    static string RecentOutputs(string scope,string format){
        var parts=format.Split(new[]{' '},StringSplitOptions.RemoveEmptyEntries);
        int page=1;
        if(parts.Length<1||parts.Length>2||(parts.Length==2&&(!Int32.TryParse(parts[1],out page)||page<1||page>8)))
            throw new InvalidDataException("页码须为 1 至 8。");
        var names=new[]{"全部","文档","表格","截图","录屏","资料包"};
        int idx=Array.IndexOf(names,parts[0]);
        format=idx>=0?Formats[idx]:parts[0];
        if(!Formats.Contains(format))throw new InvalidDataException("请选择全部、文档、表格、截图、录屏或资料包。");
        var rows=ListedOutputs(scope,format);
        int pages=Math.Max(1,(rows.Length+7)/8);
        if(page>pages)throw new InvalidDataException("此分类只有 "+pages+" 页。");
        var visible=rows.Skip((page-1)*8).Take(8).ToArray();
        var data=visible.Select(r=>new {id=r.Id,format=r.Format,bytes=r.Size,
            utc=new DateTime(r.Created,DateTimeKind.Utc).ToString("o",CultureInfo.InvariantCulture)}).ToArray();
        ReplyData=new {items=data,total=rows.Length,page=page,pages=pages};
        if(rows.Length==0)return "当前范围暂无这类成果记录。";
        var lines=visible.Select(r=>r.LocalTime.Substring(5,11)+"  "+Description(r.Format)+"  "+SizeLabel(r.Size)+"  "+r.Id);
        return "生成记录 · 第 "+page+" / "+pages+" 页 · 共 "+rows.Length+" 份 · 尚未核对文件\n"+String.Join("\n",lines)
            +"\n输入 核对成果 编号 查路径，或 交给桌面 编号。";
    }
    static OutputEntry FindOutput(string scope,string id){
        if(id==null||!Regex.IsMatch(id,@"\A[zZ]?[0-9a-fA-F]{10}\z"))throw new InvalidDataException("需要十位成果编号或带 z 前缀的资料包编号。");
        var row=History(id.Length==11?ReceiptScope(scope,"zip"):scope).SingleOrDefault(r=>String.Equals(r.Id,id,StringComparison.OrdinalIgnoreCase));
        if(row==null)throw new InvalidDataException("当前范围没有该成果记录。");
        return row;
    }
    static string VerifyOutput(string scope,OutputEntry item) {
        using(var input=OpenVerified(scope,item))return input.Name;
    }
    static FileStream OpenVerified(string scope,OutputEntry item){
        FileStream input=null;
        try{
            var dir=OutputFolder(scope,false);
            if(dir==null||!item.Valid())throw new InvalidDataException();
            string path=Path.Combine(dir,item.Name);
            input=SingleFile(path,FileShare.Read);
            if(input.Length!=item.Size||FileDigest(input)!=item.Digest)throw new InvalidDataException();
            input.Position=0;
            return input;
        }catch(Exception){
            if(input!=null)input.Dispose();
            throw new InvalidDataException("成果已移动、变更或无法安全读取，请手动确认。");
        }
    }
    sealed class OutputPass {
        public string Scope {get;set;}
        public string Id {get;set;}
        public string Digest {get;set;}
        public string Gate {get;set;}
        public long Expires {get;set;}
    }
    // Rotate the pending grant at redemption. Even restoring a consumed token
    // under the original name cannot redeem it a second time.
    static void RotatePass(string scope,OutputEntry item,string expected,string next){
        UpdateHistory(ReceiptScope(scope,item.Format),rows=>{
            var found=rows.SingleOrDefault(r=>r.Name==item.Name && r.Digest==item.Digest);
            if(found==null || (expected!=null && expected!=found.Gate))
                throw new InvalidDataException("交接已撤销或被替换。");
            found.Gate=next;
        });
    }
    static void RequirePass(OutputPass pass,OutputEntry row){
        long now=DateTime.UtcNow.Ticks;
        if(pass==null||pass.Expires<=now||pass.Expires>now+TimeSpan.TicksPerMinute*2||
            row.Id!=pass.Id||row.Digest!=pass.Digest||String.IsNullOrEmpty(pass.Gate)||row.Gate!=pass.Gate)
            throw new InvalidDataException("交接已过期、撤销或被替换。");
    }
    const string PassScope="Servant.Output.Pass.v1";
    static string OutputOperation(string op,string arg,string scope){
        if(scope=="desktop")throw new InvalidDataException("请从独立应用查看桌面成果。");
        if(op=="bundle")return SaveBundle(scope,BundleSelection(scope,arg));
        if(op=="recent")return RecentOutputs(scope,arg);
        var item=FindOutput(scope,arg);
        if(op=="revokehandoff"){
            RotatePass(scope,item,null,null);
            ReplyData=new {id=item.Id,active=false};
            return "已停止成果 "+item.Id+" 的交接。文件保留，已复制的路径不会撤回。";
        }
        if(op=="locate"&&item.Format=="zip")return LocateBundle(scope,item);
        string path=VerifyOutput(scope,item);
        if(op=="locate"){
            ReplyData=new {path=path,format=item.Format,bytes=item.Size,sha256=item.Digest,id=item.Id};
            return "已核对 "+Description(item.Format)+" · "+SizeLabel(item.Size)+"\n"+path;
        }
        if(op!="handoff")throw new InvalidDataException("未知操作。");
        CheckedDirectory(TicketFolder<OutputPass>(),true);
        var pass=new OutputPass{Scope=scope,Id=item.Id,Digest=item.Digest,Gate=Guid.NewGuid().ToString("N"),Expires=DateTime.UtcNow.AddMinutes(2).Ticks};
        var token=IssueScoped(pass,PassScope);
        RotatePass(scope,item,null,pass.Gate);
        ReplyData=new {ticket=token,id=item.Id,ttlSeconds=120};
        return "在文档与表格或窗口助手的“最近成果”中输入交接码。仅限本机这份文件，两分钟内一次有效。取消用 撤销交接 "+item.Id+"。\n"+token;
    }
    static OutputPass TakeOutput(string token) {
        CheckedDirectory(TicketFolder<OutputPass>(),false);
        var pass=RedeemOnce<OutputPass>(token,PassScope);
        if(pass==null||String.IsNullOrEmpty(pass.Scope)||pass.Scope=="desktop")
            throw new InvalidDataException("交接码已失效。");
        var row=FindOutput(pass.Scope,pass.Id);
        RequirePass(pass,row);
        VerifyOutput(pass.Scope,row);
        var session=Guid.NewGuid().ToString("N");
        RotatePass(pass.Scope,row,pass.Gate,session);
        pass.Gate=session;
        return pass;
    }
}
