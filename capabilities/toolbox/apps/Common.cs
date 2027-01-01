using System;
using System.Collections.Generic;
using System.IO;
using System.Drawing;
using System.Text;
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
