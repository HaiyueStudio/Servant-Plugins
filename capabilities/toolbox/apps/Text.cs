using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;

// Runs entirely in memory. The GUI and --tool both invoke Transform().
internal static partial class App {
    static readonly string[] Methods={"count","unique","tasks","tidy"};
    static readonly string[] Labels={"字数统计","逐行去重","提取待办","整理空格"};
    const int Limit=16000;

    sealed class Result {
        public string text;
        public string summary;
        public int lines;
        public int count;
        public int han;
        public int words;
        public int characters;
    }
    static bool IsHan(int c) {
        return c>=0x3400 && c<=0x4dbf || c>=0x4e00 && c<=0x9fff ||
            c>=0xf900 && c<=0xfaff || c>=0x20000 && c<=0x2fa1f || c>=0x30000 && c<=0x323af;
    }
    static IEnumerable<string> OpenTasks(string[] lines) {
        int fence=0;
        char marker=' ';
        foreach(string raw in lines) {
            string line=raw.TrimStart();
            if(line.Length>=3 && (line[0]==96 || line[0]=='~')){
                int n=1;
                while(n<line.Length && line[n]==line[0])n++;
                if(n>=3){
                    if(fence==0){marker=line[0]; fence=n;}
                    else if(line[0]==marker && n>=fence && line.Substring(n).Trim().Length==0)fence=0;
                    continue;
                }
            }
            if(fence!=0)continue;
            var match=Regex.Match(line,@"^(?:[-*+]|\d+[.)])\s+\[ \]\s+(.+)$");
            if(match.Success && match.Groups[1].Value.Trim().Length>0)
                yield return "- [ ] "+match.Groups[1].Value.Trim();
        }
    }
    static IEnumerable<string> Tidy(string[] lines) {
        bool haveText=false, gap=false;
        foreach(string raw in lines) {
            string line=Regex.Replace(raw.Trim(),@"[ \t\u3000]+"," ");
            if(line==""){gap=haveText;continue;}
            if(gap)yield return "";
            yield return line;
            gap=false;
            haveText=true;
        }
    }
    static Result Transform(string op,string source) {
        if(String.IsNullOrWhiteSpace(source))throw new InvalidDataException("请先输入文字。");
        if(Utf8.GetByteCount(source)>Limit)throw new InvalidDataException("输入最多 16000 个 UTF-8 字节。");
        if(source.Any(c=>Char.IsControl(c) && c!='\t' && c!='\r' && c!='\n'))
            throw new InvalidDataException("输入中含不支持的控制字符。");
        string normalized=source.Replace("\r\n","\n").Replace('\r','\n');
        string[] lines=normalized.TrimEnd('\n').Split('\n');
        var r=new Result{lines=lines.Length};
        for(int i=0;i<normalized.Length;i++){
            if(!Char.IsWhiteSpace(normalized[i]))r.characters++;
            if(IsHan(Char.ConvertToUtf32(normalized,i)))r.han++;
            if(Char.IsHighSurrogate(normalized[i]))i++;
        }
        r.words=Regex.Matches(normalized,@"[a-zA-Z]+(?:['’-][a-zA-Z]+)*").Count;
        if(op=="count"){
            r.count=r.characters;
            r.summary=String.Format("{0} 行 · {1} 个非空白字符 · {2} 个汉字 · {3} 个英文词",r.lines,r.characters,r.han,r.words);
            r.text=r.summary;
            return r;
        }
        string[] output;
        if(op=="unique"){
            var seen=new HashSet<string>(StringComparer.Ordinal);
            output=lines.Select(x=>x.Trim()).Where(x=>x.Length>0 && seen.Add(x)).ToArray();
            r.summary=String.Format("保留 {0} 行 · 移除 {1} 行重复或空白内容",output.Length,lines.Length-output.Length);
        }else if(op=="tasks"){
            output=OpenTasks(lines).ToArray();
            r.summary=String.Format("找到 {0} 项未完成的待办",output.Length);
        }else if(op=="tidy"){
            output=Tidy(lines).ToArray();
            r.summary=String.Format("整理后共 {0} 行",output.Length);
        }else throw new InvalidDataException("未知的文本操作。");
        r.count=output.Length;
        r.text=String.Join("\n",output);
        return r;
    }
    static string Perform(string op,string arg,string scope) {
        var r=Transform(op,arg);
        ReplyData=r;
        if(op=="count" || r.text.Length==0)return r.summary;
        if(r.text.Length<=800)return r.summary+"\n"+r.text;
        int cut=Char.IsHighSurrogate(r.text[799])?799:800;
        return r.summary+"\n"+r.text.Substring(0,cut)+"\n… 仅预览前段，完整内容可在文本助手中处理。";
    }
    static Form Desktop() {
        var f=Panel("文本助手",555);
        Place(f,new Label(),24,61,574,28,"只处理在此输入的文字。不会自动读取剪贴板或保存内容。");
        var mode=Place(f,new ComboBox {DropDownStyle=ComboBoxStyle.DropDownList},24,99,185,36,"");
        mode.Items.AddRange(Labels);
        var sample=ButtonAt(f,"填入样例",222,94,115);
        var run=ButtonAt(f,"处理",348,94,119);
        var copy=ButtonAt(f,"复制结果",478,94,118);
        var note=Place(f,new Label(),24,146,574,32,"");
        Place(f,new Label(),24,182,270,26,"输入");
        Place(f,new Label(),318,182,270,26,"结果");
        var input=Place(f,new TextBox { Multiline=true, ScrollBars=ScrollBars.Vertical,AcceptsReturn=true,MaxLength=Limit},24,211,278,276,"");
        var output=Place(f,new TextBox { Multiline=true, ScrollBars=ScrollBars.Vertical,ReadOnly=true,BackColor=Color.White},318,211,278,276,"");
        var status=Place(f,new Label(),24,504,574,40,"");
        string[] tips={"字符不含空白。英文词按字母与连字符统计。","忽略空行和首尾空白，保留第一处，区分大小写。","仅提取 Markdown 未勾选项，跳过围栏代码块。","合并连续空格、制表符与空行。请勿用于代码。"};
        Action refresh=()=>{
            output.Clear();
            copy.Enabled=false;
            note.Text=tips[mode.SelectedIndex];
            int n=Utf8.GetByteCount(input.Text);
            status.Text=n+" / "+Limit+" 字节";
            run.Enabled=n<=Limit&&!String.IsNullOrWhiteSpace(input.Text);
        };
        mode.SelectedIndexChanged+=(o,e)=>refresh();
        input.TextChanged+=(o,e)=>refresh();
        sample.Click+=(o,e)=>input.Text="项目   进度\r\n- [x] 整理建议\r\n- [ ] 准备周报\r\n- [ ] 准备周报\r\n\r\n  记录    本周结果";
        run.Click+=(o,e)=>{
            try{
                var r=Transform(Methods[mode.SelectedIndex],input.Text);
                output.Text=r.text.Replace("\n","\r\n");
                status.Text=r.summary;
                copy.Enabled=output.Text.Length>0;
            }catch(Exception ex){status.Text=ex.Message;}
        };
        copy.Click+=(o,e)=>{
            try{Clipboard.SetText(output.Text);status.Text="结果已复制。";}
            catch(System.Runtime.InteropServices.ExternalException){status.Text="剪贴板被占用，请稍后再试。";}
        };
        mode.SelectedIndex=0;
        return f;
    }
}
