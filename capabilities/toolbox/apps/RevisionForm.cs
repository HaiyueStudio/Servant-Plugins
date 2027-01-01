using System;
using System.IO;
using System.Drawing;
using System.Threading.Tasks;
using System.Windows.Forms;

internal static partial class App {
    static Form RevisionForm(){
        var f=Panel("编辑已有文件的副本",645);
        var binding=ScopeField(f,561);
        var pick=ButtonAt(f,"选择文件",24,64,118);
        var source=Place(f,new TextBox{ReadOnly=true,AccessibleName="原文件"},154,69,440,30,"");
        var operation=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList},24,119,186,30,"");
        var find=Place(f,new TextBox{MaxLength=512,AccessibleName="查找文本或单元格地址"},226,119,368,30,"");
        var hint=Place(f,new Label(),24,160,570,50,"选择本地 DOCX 或 XLSX，最多 4 MiB。只处理简单文件，不会写回原文件。");
        var value=Place(f,new TextBox{Multiline=true,MaxLength=4096,ScrollBars=ScrollBars.Vertical,AccessibleName="新内容"},24,211,570,118,"");
        var save=ButtonAt(f,"另存副本",24,347,156);
        var grant=ButtonAt(f,"授权给桌宠",196,347,154);
        var revoke=ButtonAt(f,"撤销授权",366,347,135);
        var result=Place(f,new TextBox{ReadOnly=true,Multiline=true,ScrollBars=ScrollBars.Vertical,AccessibleName="操作结果"},24,406,570,79,"");
        Place(f,new Label(),24,495,570,63,"授权仅限本次文件与填写的修改，2 分钟内有效。原件有变动会中止。只处理信任的文件，副本可能保留原文档的元数据和旧内容。");
        bool sheet=false,busy=false;
        string last=null;
        Action ready=()=>{
            pick.Enabled=binding.Enabled=!busy;
            bool selected=!busy&&operation.SelectedIndex>=0;
            operation.Enabled=value.Enabled=save.Enabled=grant.Enabled=selected;
            find.Enabled=selected&&(sheet||operation.SelectedIndex==0);
            revoke.Enabled=!busy&&last!=null;
        };
        ready();
        f.FormClosing+=(o,e)=>{if(busy)e.Cancel=true;};
        operation.SelectedIndexChanged+=(o,e)=>{
            ready();
            if(operation.SelectedIndex<0)return;
            hint.Text=sheet?"上方填现有单元格地址，如 B2。下方输入新内容。只支持单页、无公式、无合并的普通表格，数字沿用原有格式。":
                operation.SelectedIndex==0?"上方填要查找的唯一正文片段，下方输入新内容。只支持一个段落内的连续文本。":
                "在下方填写要追加到正文末尾的普通段落，每行一段。";
        };
        pick.Click+=(o,e)=>{
            using(var dialog=new OpenFileDialog{Filter="Office 文件|*.docx;*.xlsx",RestoreDirectory=true,DereferenceLinks=false}){
                if(dialog.ShowDialog(f)!=DialogResult.OK)return;
                source.Text=dialog.FileName;
                sheet=String.Equals(Path.GetExtension(source.Text),".xlsx",StringComparison.OrdinalIgnoreCase);
                operation.Items.Clear();find.Clear();value.Clear();result.Clear();
                operation.Items.AddRange(sheet?new[]{"写入文本","写入数字"}:new[]{"替换唯一文本","追加段落"});
                operation.SelectedIndex=0;
            }
        };
        revoke.Click+=(o,e)=>{
            result.Text=Revoke(last)?"已撤销上次授权。":"授权已失效或已使用。";
            last=null;ready();
        };
        foreach(var button in new[]{save,grant})button.Click+=async(o,e)=>{
            if(busy)return;
            busy=true;ready();
            var path=source.Text;
            var action=(sheet?new[]{"text","number"}:new[]{"replace","append"})[operation.SelectedIndex];
            var lookup=action=="append"?"":find.Text;
            var replacement=value.Text;
            result.Text="检查文件与修改内容…";
            try{
                var plan=await Task.Run(()=>Review(path,action,lookup,replacement));
                if(button==grant){
                    string code=IssueScoped(plan,binding.Text);
                    Revoke(last);last=code;
                    result.Text="/tools 编辑副本 "+code;
                }else result.Text=await Task.Run(()=>ApplyRevision(plan,"desktop"));
                result.SelectAll();result.Focus();
            }catch(Exception ex){result.Text="未完成。"+ex.Message;}
            finally{busy=false;ready();}
        };
        return f;
    }
}
