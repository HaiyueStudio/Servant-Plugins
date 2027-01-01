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
    static string IssueOnce<T>(T target){
        Directory.CreateDirectory(Grants);
        foreach(string file in Directory.EnumerateFiles(Grants,"*.once").Take(300)){
            try{if(File.GetLastWriteTimeUtc(file)<DateTime.UtcNow.AddMinutes(-3))File.Delete(file);}catch(IOException){}
        }
        byte[] nonce=new byte[16];
        using(var rng=RandomNumberGenerator.Create())rng.GetBytes(nonce);
        string token=BitConverter.ToString(nonce).Replace("-","");
        var bytes=ProtectedData.Protect(Utf8.GetBytes(Json.Serialize(target)),Purpose<T>(),DataProtectionScope.CurrentUser);
        if(bytes.Length>65536)throw new InvalidDataException("授权信息过长。");
        using(var f=new FileStream(Path.Combine(Grants,token+".once"),FileMode.CreateNew,FileAccess.Write,FileShare.None))
            f.Write(bytes,0,bytes.Length);
        return token;
    }
    internal static bool Revoke(string code){
        if(code==null||code.Length!=32||!code.All(Uri.IsHexDigit))return false;
        string file=Path.Combine(Grants,code+".once");
        if(!File.Exists(file))return false;
        try{File.Delete(file);return true;}catch(IOException){return false;}
    }
    static T RedeemOnce<T>(string arg){
        if(String.IsNullOrEmpty(arg)||arg.Length!=32||!arg.All(Uri.IsHexDigit))
            throw new InvalidDataException("请从桌面工具复制授权指令。");
        string path=Path.Combine(Grants,arg+".once");
        if(!File.Exists(path))throw new InvalidDataException("授权不存在或已用过。");
        using(var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.None,4096,FileOptions.DeleteOnClose)){
            if(f.Length>65536)throw new InvalidDataException();
            byte[] data=new BinaryReader(f).ReadBytes((int)f.Length);
            return Json.Deserialize<T>(Utf8.GetString(ProtectedData.Unprotect(data,Purpose<T>(),DataProtectionScope.CurrentUser)));
        }
    }
    static string Save(string scope, string extension, Action<Stream> write) {
        string directory=Path.Combine(Home,"output",ScopeKey(scope));
        Directory.CreateDirectory(directory);
        string dest=Path.Combine(directory,DateTime.Now.ToString("yyyyMMdd-HHmmss-")+Guid.NewGuid().ToString("N").Substring(0,10)+extension);
        var tmp=dest+".tmp";
        try{
            using(var stream=new FileStream(tmp,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None))write(stream);
            File.Move(tmp,dest);
            return dest;
        } finally {if(File.Exists(tmp))File.Delete(tmp);}
    }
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
    static void Respond(bool ok,string msg) {
        var data=Utf8.GetBytes(Json.Serialize(new {ok=ok,message=msg})+"\n");
        try{using(var s=Console.OpenStandardOutput())s.Write(data,0,data.Length);}
        catch(IOException){} // The caller may already have ended the session.
    }
    [STAThread]
    internal static int Main(string[] args) {
        if(args.Length==0) {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(Desktop());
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
                if(String.IsNullOrWhiteSpace(scope)||scope.Length>512)throw new InvalidDataException("缺少作用域");
                Respond(true,Perform((string)input["op"],(string)input["arg"],scope));
            }
            return 0;
        }catch(Exception e){ Respond(false,e.Message.Substring(0,Math.Min(e.Message.Length,400)));return 1; }
    }
}
