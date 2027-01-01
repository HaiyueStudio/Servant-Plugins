using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Windows.Forms;

internal static partial class App {
    static bool ConfirmGuide(Form owner,string summary){
        return MessageBox.Show(owner,summary,"核对图文说明",MessageBoxButtons.OKCancel,
            MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.OK;
    }
    sealed class GuideItem {
        internal GuideStep Step;
        internal GuidePhoto Image;
    }
    static Form GuideForm(Func<Form,string,bool> confirm){
        var f=Panel("图文说明",630);
        f.ClientSize=new Size(944,630);
        f.StartPosition=FormStartPosition.CenterParent;
        var badge=Place(f,new Label{TextAlign=ContentAlignment.MiddleRight,UseMnemonic=false,AutoEllipsis=true,
            AccessibleName="来源范围"},506,20,414,32,"请选择截图来源");
        Place(f,new Label(),24,69,90,25,"文档标题");
        var title=Place(f,new TextBox{AccessibleName="说明标题",MaxLength=80},118,65,802,30,"操作说明");
        var desktop=Place(f,new ComboBox{AccessibleName="桌面截图",DropDownStyle=ComboBoxStyle.DropDownList},24,111,300,30,"");
        var add=ButtonAt(f,"添加桌面截图",335,105,139);
        var code=Place(f,new TextBox{AccessibleName="截图交接码",UseSystemPasswordChar=true,MaxLength=100},492,111,280,30,"");
        var take=ButtonAt(f,"接收截图",784,105,136);
        Place(f,new Label(),24,157,895,41,"从桌面成果选择，或输入 /tools 交给桌面 生成的单张截图交接码。桌面和桌宠分开使用，每份最多 6 张。");
        Place(f,new Label(),24,202,215,27,"步骤顺序");
        var enlarge=ButtonAt(f,"查看原图",451,188,118);
        var size=Place(f,new Label{TextAlign=ContentAlignment.MiddleRight},582,201,338,27,"");
        var list=Place(f,new ListBox{AccessibleName="截图顺序",IntegralHeight=false,HorizontalScrollbar=true},
            24,235,407,137,"");
        var up=ButtonAt(f,"上移",24,385,125);
        var down=ButtonAt(f,"下移",164,385,125);
        var remove=ButtonAt(f,"移除",305,385,126);
        Place(f,new Label(),24,447,385,28,"选中步骤的说明    ·    最多 120 字");
        var caption=Place(f,new TextBox{AccessibleName="步骤说明",MaxLength=120},24,477,407,29,"");
        var preview=Place(f,new PictureBox{AccessibleName="截图预览",SizeMode=PictureBoxSizeMode.Zoom,
            BackColor=Color.FromArgb(220,231,236)},451,235,469,271,"");
        var save=ButtonAt(f,"生成文档",24,526,141);
        var authorize=ButtonAt(f,"授权给桌宠",177,526,144);
        var revoke=ButtonAt(f,"撤销授权",333,526,131);
        var expiry=Place(f,new Label{AccessibleName="有效时间",TextAlign=ContentAlignment.MiddleRight},470,526,450,40,"");
        var result=Place(f,new TextBox{AccessibleName="图文说明结果",ReadOnly=true},24,581,896,30,"");
        var items=new List<GuideItem>();
        string scope=null,lastCode=null;
        Guide lastGuide=null;
        Form viewer=null;
        bool drawing=false,confirming=false;
        var timer=new Timer{Interval=1000};
        Action clearPreview=()=>{
            var old=preview.Image;
            preview.Image=null;
            if(old!=null)old.Dispose();
        };
        Action buttons=()=>{
            int i=list.SelectedIndex;
            up.Enabled=i>0;
            down.Enabled=i>=0&&i+1<items.Count;
            enlarge.Enabled=caption.Enabled=remove.Enabled=i>=0;
            bool room=items.Count<6;
            desktop.Enabled=(scope==null||scope=="desktop")&&room;
            add.Enabled=desktop.Enabled&&desktop.SelectedIndex>=0;
            code.Enabled=take.Enabled=scope!="desktop"&&room;
            bool ready=items.Count>0&&items.All(x=>!String.IsNullOrWhiteSpace(x.Step.Caption))&&
                !String.IsNullOrWhiteSpace(title.Text);
            save.Enabled=ready&&scope=="desktop";
            authorize.Enabled=ready&&scope!="desktop";
            revoke.Enabled=lastCode!=null;
            badge.Text=scope==null?"请选择截图来源":scope=="desktop"?"本机桌面成果":"桌宠范围    "+scope;
        };
        Func<int,string> line=i=>(i+1)+"    "+items[i].Step.Id+"    "+
            (String.IsNullOrWhiteSpace(items[i].Step.Caption)?"请补充说明":items[i].Step.Caption);
        Action select=()=>{
            if(drawing)return;
            drawing=true;
            try{
                clearPreview();
                var index=list.SelectedIndex;
                caption.Text="";
                size.Text="";
                if(index>=0){
                    var item=items[index];
                    caption.Text=item.Step.Caption;
                    preview.Image=item.Image.Preview();
                    size.Text="第 "+(index+1)+" / "+items.Count+" 步      "+item.Image.Width+" × "+item.Image.Height+" 像素";
                }
                buttons();
            }finally{drawing=false;}
        };
        Action<int> draw=index=>{
            drawing=true;
            list.Items.Clear();
            for(int i=0;i<items.Count;i++)list.Items.Add(line(i));
            list.SelectedIndex=index;
            if(index<0){scope=null;expiry.Text="";}
            drawing=false;
            select();
        };
        Action<string> reset=notice=>{
            if(viewer!=null)viewer.Close();
            items.Clear();code.Clear();title.Text="操作说明";
            draw(-1);result.Text=notice;
        };
        Action checkPasses=()=>{
            if(scope==null||scope=="desktop"){
                expiry.Text=lastGuide==null?"":"上一份授权还剩 "+Math.Max(0,
                    (lastGuide.Steps.Min(s=>s.Expires)-DateTime.UtcNow.Ticks)/TimeSpan.TicksPerSecond)+" 秒";
                return;
            }
            var records=History(scope);
            foreach(var item in items)item.Step.Check(scope,records.SingleOrDefault(r=>r.Id==item.Step.Id));
            long remaining=items.Min(i=>i.Step.Expires)-DateTime.UtcNow.Ticks;
            expiry.Text="最早的截图授权还剩 "+Math.Max(0,remaining/TimeSpan.TicksPerSecond)+" 秒";
        };
        timer.Tick+=(o,e)=>{
            if(confirming)return;
            if(lastGuide!=null&&lastGuide.Steps.Any(s=>s.Expires<=DateTime.UtcNow.Ticks)){
                Revoke(lastCode);lastCode=null;lastGuide=null;buttons();
                if(result.Text.StartsWith("/tools "))result.Text="上一份图文说明授权已过期。";
            }
            try{checkPasses();}catch(Exception){reset("截图交接已过期、撤销或无法核对。请重新接收。");}
        };
        enlarge.Click+=(o,e)=>{
            try{
                checkPasses();
                var item=items[list.SelectedIndex];
                using(var image=item.Image.Preview())
                using(var dialog=new Form{Text="原始截图    "+item.Step.Id,StartPosition=FormStartPosition.CenterParent,
                           MinimizeBox=false,ShowInTaskbar=false,BackColor=Color.FromArgb(27,44,57)}){
                    var max=Screen.FromControl(f).WorkingArea.Size;
                    dialog.ClientSize=new Size(Math.Min(max.Width*4/5,Math.Max(320,image.Width+22)),
                                               Math.Min(max.Height*4/5,Math.Max(180,image.Height+22)));
                    var canvas=new Panel{Dock=DockStyle.Fill,AutoScroll=true};
                    canvas.Controls.Add(new PictureBox{AccessibleName="原始截图",Image=image,Size=image.Size,
                        SizeMode=PictureBoxSizeMode.Normal});
                    dialog.Controls.Add(canvas);
                    dialog.KeyPreview=true;
                    dialog.KeyDown+=(sender,key)=>{if(key.KeyCode==Keys.Escape)dialog.Close();};
                    viewer=dialog;
                    dialog.ShowDialog(f);
                }
            }catch(Exception){reset("截图无法核对，未显示原图。");}
            finally{viewer=null;}
        };
        list.SelectedIndexChanged+=(o,e)=>select();
        title.TextChanged+=(o,e)=>{buttons();result.Clear();};
        caption.TextChanged+=(o,e)=>{
            int i=list.SelectedIndex;
            if(drawing||i<0)return;
            items[i].Step.Caption=caption.Text;
            drawing=true;
            list.Items[i]=line(i);
            drawing=false;
            buttons();result.Clear();
        };
        Action<int> move=delta=>{
            int i=list.SelectedIndex;
            var item=items[i];
            items.RemoveAt(i);
            if(delta!=0)items.Insert(i+delta,item);
            draw(Math.Min(i+delta,items.Count-1));
            if(items.Count==0)title.Text="操作说明";
            result.Clear();
        };
        up.Click+=(o,e)=>move(-1);
        down.Click+=(o,e)=>move(1);
        remove.Click+=(o,e)=>move(0);
        Action<OutputEntry,OutputPass> append=(row,pass)=>{
            string owner=pass==null?"desktop":pass.Scope;
            if(scope!=null&&scope!=owner)throw new InvalidDataException("只能组合同一档案、同一项目的截图。");
            if(items.Count>=6||items.Any(i=>i.Step.Id==row.Id))
                throw new InvalidDataException("每份最多 6 张不同截图。");
            var step=new GuideStep{Id=row.Id,Digest=row.Digest,Caption="",Gate=pass==null?null:pass.Gate,
                Expires=pass==null?0:pass.Expires};
            var image=GuidePhoto.Read(owner,step,row);
            if(items.Sum(i=>i.Image.Bytes.Length)+image.Bytes.Length>GuideBytes||
               items.Sum(i=>i.Image.Pixels)+image.Pixels>GuidePixels)
                throw new InvalidDataException("截图合计不能超过 3.75 MiB 或 1200 万像素。");
            scope=owner;
            items.Add(new GuideItem{Step=step,Image=image});
            draw(items.Count-1);
            result.Text="请核对图片并填写这一步的说明。";
            checkPasses();
            caption.Focus();
        };
        var local=new List<OutputEntry>();
        desktop.SelectedIndexChanged+=(o,e)=>buttons();
        add.Click+=(o,e)=>{
            try{
                var row=local[desktop.SelectedIndex];
                var current=FindOutput("desktop",row.Id);
                if(current.Digest!=row.Digest)throw new InvalidDataException("桌面成果已变化。");
                append(row,null);
            }catch(Exception ex){result.Text=ex.Message;}
        };
        take.Click+=(o,e)=>{
            try{
                string token=code.Text.Trim();
                code.Clear();
                var pass=TakeOutput(token);
                append(FindOutput(pass.Scope,pass.Id),pass);
            }catch(Exception ex){result.Text=ex.Message;}
        };
        Action cancel=()=>{
            if(lastCode==null)return;
            CloseGuide(lastGuide,true);
            Revoke(lastCode);
            lastCode=null;lastGuide=null;buttons();
        };
        revoke.Click+=(o,e)=>{
            try{cancel();result.Text="已撤销未使用的授权。已开始的任务和已生成的文件不会撤回。";}
            catch(Exception){result.Text="撤销失败。可在对应档案撤销截图交接。";}
        };
        foreach(var button in new[]{save,authorize}){
            button.Click+=(o,e)=>{
                if(confirming)return;
                confirming=true;
                try{
                    var guide=new Guide{Scope=scope,Title=title.Text.Trim(),Steps=items.Select(i=>i.Step).ToArray()};
                    guide.Validate(scope);
                    checkPasses();
                    var summary=String.Join("\n",guide.Steps.Select((s,i)=>(i+1)+"    "+s.Id+"    "+s.Caption));
                    bool direct=button==save;
                    if(direct!=(scope=="desktop"))throw new InvalidOperationException("请核对截图来源。");
                    string message=guide.Title+"\n"+badge.Text+"\n\n"+summary+
                        "\n\n原始截图将完整嵌入 Word。请检查遮挡和敏感内容。"+
                        (direct?"\n将保存到本机桌面成果。":"\n只授权给该档案，截止时间以最早的截图授权为准。");
                    if(!confirm(f,message)){result.Text="已取消，未生成或授权。";return;}
                    if(direct){
                        string notice=WriteGuide(guide,scope);
                        result.Text=HistoryWarning+notice.Replace("\n","  ");
                    }else{
                        GuidePictures(guide,scope);
                        checkPasses();
                        cancel();
                        lastCode=IssueScoped(guide,scope);
                        lastGuide=guide;
                        reset("/tools 图文说明 "+lastCode);
                        checkPasses();
                    }
                    result.SelectAll();result.Focus();
                }catch(Exception ex){result.Text=ex.Message;}
                finally{confirming=false;}
            };
        }
        f.Shown+=(o,e)=>{
            try{
                local.AddRange(History("desktop").Where(r=>r.Format=="png"));
                foreach(var row in local)desktop.Items.Add(row.LocalTime+"    "+row.Id);
                if(local.Count>0)desktop.SelectedIndex=0;
                else result.Text="暂无桌面截图。可用窗口助手截图，或在右上方接收桌宠的截图交接码。";
            }catch(Exception ex){result.Text=ex.Message;}
            buttons();timer.Start();
        };
        f.FormClosed+=(o,e)=>{timer.Dispose();clearPreview();};
        draw(-1);
        return f;
    }
}
