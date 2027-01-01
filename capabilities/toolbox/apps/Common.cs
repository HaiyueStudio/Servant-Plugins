using System;
using System.Collections.Generic;
using System.IO;
using System.Drawing;
using System.Text;
using System.Linq;
using System.Security.Cryptography;
using System.Windows.Forms;
using System.Web.Script.Serialization;

internal static partial class App {
    internal static readonly JavaScriptSerializer Json = new JavaScriptSerializer { MaxJsonLength = 65536, RecursionLimit = 8 };
    internal static readonly Encoding Utf8 = new UTF8Encoding(false,true);
    internal static string Home {
        get { return Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA"),"HaiyuePet","tools"); }
    }
    internal static string ScopeKey(string scope) {
        using(var h=SHA256.Create())return BitConverter.ToString(h.ComputeHash(Utf8.GetBytes(scope))).Replace("-","").Substring(0,24);
    }
    static string Grants { get{return Path.Combine(Home,"once");} }
    // Separate grants for each operation family. Existing 0.2 window tickets remain valid.
    static byte[] Purpose<T>(){return typeof(T).Name=="Ticket"?null:Utf8.GetBytes("Servant."+typeof(T).Name+".1");}
    static TextBox ScopeField(Form f,int y){
        Place(f,new Label(),24,y+4,134,28,"限定桌宠范围");
        var field=Place(f,new TextBox{AccessibleName="限定桌宠范围",MaxLength=1024},164,y,430,30,"");
        Place(f,new Label{AccessibleName="范围说明"},24,y+37,574,44,"可粘贴 /tools 当前范围 的完整结果。留空时任何持码的档案都可用。");
        return field;
    }
    static byte[] BoundPurpose<T>(string scope,string token){
        if(String.IsNullOrWhiteSpace(scope)||scope.Any(Char.IsControl)||Utf8.GetByteCount(scope)>512)
            throw new InvalidDataException("请填写完整的桌宠范围，或留空。");
        using(var h=SHA256.Create())return h.ComputeHash(Utf8.GetBytes(
            "Servant.once.2\0"+typeof(T).Name+"\0"+token.ToUpperInvariant()+"\0"+scope));
    }
    static string TicketFolder<T>() {
        return typeof(T)==typeof(OutputPass)?Path.Combine(Grants,"outputs"):Grants;
    }
    static string IssueOnce<T>(T target){return IssueScoped(target,"");}
    static string IssueScoped<T>(T target,string scope){
        string directory=TicketFolder<T>();
        Directory.CreateDirectory(directory);
        foreach(string file in Directory.EnumerateFiles(directory,"*.once").Take(300)){
            try{if(File.GetLastWriteTimeUtc(file)<DateTime.UtcNow.AddMinutes(-3))File.Delete(file);}catch(IOException){}
        }
        byte[] nonce=new byte[16];
        using(var rng=RandomNumberGenerator.Create())rng.GetBytes(nonce);
        string token=BitConverter.ToString(nonce).Replace("-","");
        bool bound=!String.IsNullOrEmpty(scope);
        var entropy=bound?BoundPurpose<T>(scope,token):Purpose<T>();
        var bytes=ProtectedData.Protect(Utf8.GetBytes(Json.Serialize(target)),entropy,DataProtectionScope.CurrentUser);
        if(bound)bytes=new byte[]{83,84,71,2}.Concat(bytes).ToArray();
        if(bytes.Length>65536)throw new InvalidDataException("授权信息过长。");
        using(var f=new FileStream(Path.Combine(directory,token+".once"),FileMode.CreateNew,FileAccess.Write,FileShare.None))
            f.Write(bytes,0,bytes.Length);
        return token;
    }
    internal static bool Revoke(string code){
        if(code==null||code.Length!=32||!code.All(Uri.IsHexDigit))return false;
        string file=Path.Combine(Grants,code+".once");
        if(!File.Exists(file))return false;
        try{File.Delete(file);return true;}catch(IOException){return false;}
    }
    static T RedeemOnce<T>(string arg,string scope,bool requireBound=false){
        // A second client can race DeleteOnClose. Windows file errors include
        // the full path (and hence the secret ticket). Never forward those.
        try{return OpenGrant<T>(arg,scope,requireBound);}
        catch(InvalidDataException){throw;}
        catch(IOException){throw new InvalidDataException("授权正在使用、已失效或无法读取。");}
        catch(UnauthorizedAccessException){throw new InvalidDataException("无法访问授权或授权已失效。");}
    }
    static T OpenGrant<T>(string arg,string scope,bool requireBound){
        if(String.IsNullOrEmpty(arg)||arg.Length!=32||!arg.All(Uri.IsHexDigit))
            throw new InvalidDataException("请从桌面工具复制授权指令。");
        string directory=TicketFolder<T>();
        if(requireBound){
            foreach(var dir in new[]{Path.GetDirectoryName(Home),Home,Grants,Path.Combine(Grants,"charts"),Path.Combine(Grants,"charts",ScopeKey(scope))}){
                if(!Directory.Exists(dir))throw new InvalidDataException("本档案与项目没有该图表草稿。");
                if((File.GetAttributes(dir)&FileAttributes.ReparsePoint)!=0)throw new InvalidDataException("草稿目录不可用。");
                directory=dir;
            }
        }
        string path=Path.Combine(directory,arg+".once");
        if(!File.Exists(path))throw new InvalidDataException("授权不存在或已用过。");
        if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)throw new InvalidDataException("不支持链接文件。");
        using(var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.None,4096,FileOptions.DeleteOnClose)){
            if(f.Length>65536)throw new InvalidDataException();
            byte[] data=new BinaryReader(f).ReadBytes((int)f.Length);
            bool bound=data.Length>=4&&data[0]==83&&data[1]==84&&data[2]==71&&data[3]==2;
            if(requireBound&&!bound)throw new InvalidDataException("图表草稿必须限定档案与项目。");
            var entropy=bound?BoundPurpose<T>(scope,arg):Purpose<T>();
            try{
                byte[] plain=ProtectedData.Unprotect(bound?data.Skip(4).ToArray():data,entropy,DataProtectionScope.CurrentUser);
                return Json.Deserialize<T>(Utf8.GetString(plain));
            }catch(CryptographicException){throw new InvalidDataException("授权范围不匹配或授权已损坏，请重新签发。");}
        }
    }
    // Set only by local handlers. No command may supply a destination path.
    static object ReplyData;
    static T Place<T>(Form f,T element,int x,int y,int w,int h,string text) where T:Control {
        element.SetBounds(x,y,w,h);element.Text=text;f.Controls.Add(element);return element;
    }
    static Form Panel(string title,int height) {
        var f=new Form {Text=title,Font=new Font("Microsoft YaHei UI",10),BackColor=Color.FromArgb(243,247,251),
            ForeColor=Color.FromArgb(21,49,65),StartPosition=FormStartPosition.CenterScreen,FormBorderStyle=FormBorderStyle.FixedDialog,
            MaximizeBox=false,ClientSize=new Size(620,height)};
        Place(f,new Label{Font=new Font(f.Font.FontFamily,16,FontStyle.Bold)},22,16,580,42,title);
        return f;
    }
    static Button ButtonAt(Form f,string name,int x,int y,int width) {
        return Place(f,new Button{FlatStyle=FlatStyle.Flat,ForeColor=Color.White,BackColor=Color.FromArgb(13,113,101)},x,y,width,39,name);
    }
    sealed class UnverifiedAction:InvalidOperationException {
        internal UnverifiedAction(string description):base(description){}
        internal UnverifiedAction():base("已尝试操作，无法核对最终状态。请检查目标应用，不要自动重试。"){}
    }
    static object FailureProgress {get;set;}
    static void Respond(bool ok,string msg,bool uncertain=false) {
        var writer=new JavaScriptSerializer {MaxJsonLength=131072,RecursionLimit=8};
        var result=new Dictionary<string,object>{{"ok",ok},{"message",msg},{"data",ok?ReplyData:null}};
        if(uncertain)result.Add("uncertain",true);
        if(!ok&&FailureProgress!=null)result.Add("progress",FailureProgress);
        var data=Utf8.GetBytes(writer.Serialize(result)+"\n");
        try{using(var s=Console.OpenStandardOutput())s.Write(data,0,data.Length);}
        catch(IOException){} // The caller may already have ended the session.
    }
    // Optional standalone entry points must never share the --tool channel.
    static partial void Standalone(string option,ref Form window);
    [STAThread]
    internal static int Main(string[] args) {
        if(args.Length==0||(args.Length==1&&args[0]=="--frames")) {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Form window=null;
            if(args.Length==0)window=Desktop();
            else Standalone(args[0],ref window);
            if(window==null)return 2;
            Application.Run(window);
            return 0;
        }
        if(args.Length!=1||args[0]!="--tool")return 2;
        try {
            using(var r=new StreamReader(Console.OpenStandardInput(),Utf8,false)){
                char[] buf=new char[65537];
                int n=r.ReadBlock(buf,0,buf.Length);
                if(n==buf.Length)throw new InvalidDataException("输入过长");
                var input=Json.Deserialize<Dictionary<string,object>>(new string(buf,0,n));
                if(!Object.Equals(input["v"],1))throw new InvalidDataException("版本不匹配");
                string scope=(string)input["scope"];
                if(String.IsNullOrWhiteSpace(scope)||scope.Length>512||scope.Any(Char.IsControl))throw new InvalidDataException("缺少作用域");
                var answer=Perform((string)input["op"],(string)input["arg"],scope);
                Respond(true,HistoryWarning+answer);
            }
            return 0;
        }catch(Exception e){ Respond(false,e.Message.Substring(0,Math.Min(e.Message.Length,400)),e is UnverifiedAction);return 1; }
    }
}
