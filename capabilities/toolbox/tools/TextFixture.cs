using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows.Forms;

internal static class TextFixture {
    [STAThread] static int Main(string[] args) {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var assembly=Assembly.LoadFrom(Path.GetFullPath(args[0]));
        var method=assembly.GetType("App",true).GetMethod("Desktop",BindingFlags.NonPublic|BindingFlags.Static);
        using(var form=(Form)method.Invoke(null,null)){
            form.ShowInTaskbar=false;
            form.Opacity=0;
            form.Show();
            Application.DoEvents();
            var combo=form.Controls.OfType<ComboBox>().Single();
            var output=form.Controls.OfType<TextBox>().Single(t=>t.ReadOnly);
            var input=form.Controls.OfType<TextBox>().Single(t=>!t.ReadOnly);
            Func<string,Button> button=name=>form.Controls.OfType<Button>().Single(b=>b.Text==name);
            if(button("处理").Enabled||button("复制结果").Enabled)return 1;
            button("填入样例").PerformClick();
            for(int i=0;i<4;i++){
                combo.SelectedIndex=i;
                if(!button("处理").Enabled||output.Text.Length>0||button("复制结果").Enabled)return 2;
                button("处理").PerformClick();
                Application.DoEvents();
                if(output.Text.IndexOf(new[]{"汉字","准备周报","- [ ] 准备周报","项目 进度"}[i],StringComparison.Ordinal)<0||
                    !button("复制结果").Enabled)return 3;
                if(i==1){
                    if(output.Lines.Count(s=>s.Contains("准备周报"))!=1)return 4;
                    using(var frame=new Bitmap(form.Width,form.Height)){
                        form.DrawToBitmap(frame,new Rectangle(0,0,form.Width,form.Height));
                        frame.Save(args[1],System.Drawing.Imaging.ImageFormat.Png);
                    }
                }
            }
            input.Text=new string('鲸',6000);
            if(button("处理").Enabled||output.Text.Length>0)return 5;
            input.Text="无待办";
            combo.SelectedIndex=2;
            button("处理").PerformClick();
            if(button("复制结果").Enabled)return 6;
            form.Close();
        }
        Console.WriteLine("PASS independent Text window, 4 transforms, no stale preview or copy");
        return 0;
    }
}
