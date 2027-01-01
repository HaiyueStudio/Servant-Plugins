using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Drawing;
using System.Text;
internal class Fixture {
    [DllImport("user32.dll")]static extern bool ShowWindow(IntPtr h,int cmd);
    [STAThread] static void Main(string[] args){
        var f=new Form{Text="Servant P08 fixture",Width=488,Height=264,BackColor=Color.AliceBlue,StartPosition=FormStartPosition.CenterScreen};
        var entry=new TextBox{AccessibleName="测试名称",Left=40,Top=50,Width=385};
        var button=new Button{Text="确认写入",AccessibleName="确认写入",Left=40,Top=110,Width=200,Height=45};
        var label=new Label{Left=325,Top=120,Width=100,Text="0"};
        var clock=new Timer{Interval=100};
        clock.Tick+=(o,e)=>label.Text=(Int32.Parse(label.Text)+1).ToString();
        button.Click+=(o,e)=>File.WriteAllText(Path.Combine(args[0],"clicked.txt"),entry.Text);
        f.Controls.AddRange(new Control[]{entry,button,label});
        f.Shown+=(o,e)=>{
            try{
            ShowWindow(f.Handle,4);
            foreach(string op in new[]{"inspect","fill","invoke","capture","record","mismatch"}){
                var code=App.Issue(f.Handle,op=="mismatch"?"inspect":op,op=="invoke"?"确认写入":op=="fill"?"测试名称 | 小鲸小枫":"");
                File.WriteAllText(Path.Combine(args[0],op+".txt"),code);
            }
            clock.Start();}catch(Exception err){File.WriteAllText(Path.Combine(args[0],"error.txt"),err.ToString());f.Close();}
        };
        Application.Run(f);
    }
}
