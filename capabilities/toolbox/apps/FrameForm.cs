using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

internal static partial class App {
    static partial void Standalone(string option,ref Form window){
        if(option!="--frames")return;
        window=FrameForm((owner,summary)=>MessageBox.Show(owner,summary,"核对录屏帧",MessageBoxButtons.OKCancel,
            MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.OK);
        window.StartPosition=FormStartPosition.CenterScreen;
    }

    // Loading metadata does not load a recording. Each frame is decoded on
    // demand, without a thumbnail cache, external player or desktop capture.
    static Form FrameForm(Func<Form,string,bool> confirm){
        var f=Panel("录屏选帧",650);
        f.ClientSize=new Size(944,650);
        f.StartPosition=FormStartPosition.CenterParent;
        f.Controls[0].Width=215;
        var scope=Place(f,new Label{TextAlign=ContentAlignment.MiddleRight,UseMnemonic=false,
            AccessibleName="录屏来源",AutoEllipsis=true},245,20,675,30,"");
        var local=Place(f,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,AccessibleName="桌面录屏"},24,69,298,30,"");
        var open=ButtonAt(f,"打开桌面录屏",334,62,154);
        var code=Place(f,new TextBox{UseSystemPasswordChar=true,AccessibleName="录屏交接码",MaxLength=100},505,69,265,30,"");
        var take=ButtonAt(f,"接收录屏",783,62,137);
        var canvas=new Panel{BackColor=Color.FromArgb(29,49,62),AutoScroll=true};
        canvas.SetBounds(24,115,896,316);
        f.Controls.Add(canvas);
        var preview=new PictureBox{AccessibleName="录屏预览",Dock=DockStyle.Fill,SizeMode=PictureBoxSizeMode.Zoom};
        canvas.Controls.Add(preview);
        var hint=new Label{Dock=DockStyle.Fill,ForeColor=Color.White,TextAlign=ContentAlignment.MiddleCenter,
            Text="从上方选择桌面录屏，或接收桌宠交接码。\n\n仅在本机查看，不读取其他窗口。"};
        canvas.Controls.Add(hint);
        hint.BringToFront();
        var seek=Place(f,new TrackBar{Minimum=1,Maximum=1,Value=1,TickStyle=TickStyle.None,
            AccessibleName="当前帧",LargeChange=1},21,439,902,37,"");
        var prev=ButtonAt(f,"上一帧",24,480,96);
        var play=ButtonAt(f,"播放",129,480,96);
        var next=ButtonAt(f,"下一帧",234,480,96);
        var zoom=ButtonAt(f,"原尺寸",339,480,100);
        var stats=Place(f,new Label{TextAlign=ContentAlignment.MiddleRight,AccessibleName="录屏信息"},449,471,471,55,"");
        var direct=ButtonAt(f,"保存为截图",24,536,151);
        var issue=ButtonAt(f,"授权给桌宠",187,536,151);
        var revoke=ButtonAt(f,"撤销授权",350,536,125);
        var close=ButtonAt(f,"关闭录屏",487,536,125);
        var time=Place(f,new Label{TextAlign=ContentAlignment.MiddleRight,AccessibleName="录屏授权时限"},623,539,297,34,"");
        var result=Place(f,new TextBox{ReadOnly=true,AccessibleName="选帧结果"},24,595,896,31,"");
        var choices=new List<OutputEntry>();
        RecordedClip clip=null;
        OutputPass pending=null;
        string ticket=null;
        bool loading=false,actual=false,confirming=false;
        var timer=new Timer{Interval=40};
        var clock=new Stopwatch();
        int start=1;
        long checkAt=0;
        Action controls=()=>{
            bool ready=clip!=null;
            bool idle=!ready&&pending==null;
            local.Enabled=code.Enabled=take.Enabled=idle;
            open.Enabled=idle&&local.SelectedIndex>=0;
            hint.Visible=!ready;
            play.Text=clock.IsRunning?"暂停":"播放";
            play.Enabled=ready&&clip.Count>1;
            zoom.Text=actual?"适应窗口":"原尺寸";
            zoom.Enabled=close.Enabled=seek.Enabled=ready;
            prev.Enabled=ready&&seek.Value>1;
            next.Enabled=ready&&seek.Value<clip.Count;
            direct.Enabled=ready&&!clock.IsRunning&&clip.Pass==null;
            issue.Enabled=ready&&!clock.IsRunning&&clip.Pass!=null;
            revoke.Enabled=pending!=null;
            scope.Text=ready?(clip.Pass==null?"桌面录屏":clip.Scope)+"    ·    "+clip.Item.Id:
                pending==null?"仅支持窗口助手生成的无声 AVI":"待领取    "+pending.Scope+"    ·    "+pending.Id;
        };
        Action clear=()=>{
            clock.Reset();
            var old=preview.Image;
            preview.Image=null;
            if(old!=null)old.Dispose();
            if(clip!=null)clip.Dispose();
            clip=null;actual=false;
            seek.Value=seek.Maximum=1;
            canvas.AutoScrollPosition=Point.Empty;
            preview.Dock=DockStyle.Fill;
            preview.SizeMode=PictureBoxSizeMode.Zoom;
            code.Clear();stats.Text="";time.Text="";
            controls();
        };
        Action draw=()=>{
            if(loading||clip==null)return;
            try{
                if(!clock.IsRunning)clip.Check();
                var frame=clip.Draw(seek.Value);
                var old=preview.Image;
                preview.Image=frame;
                if(old!=null)old.Dispose();
                stats.Text=String.Format("{0} × {1} 像素    ·    {2} fps    ·    第 {3} / {4} 帧\n{5:0.000} 秒    /    {6:0.000} 秒",
                    clip.Width,clip.Height,clip.Rate,seek.Value,clip.Count,(seek.Value-1)/(double)clip.Rate,clip.Count/(double)clip.Rate);
                controls();
            }catch(Exception){clear();result.Text="无法核对这一帧或录屏交接已失效。";}
        };
        Action<bool> load=fromPet=>{
            if(clip!=null||pending!=null)return;
            loading=true;
            try{
                var token=code.Text.Trim();code.Clear();
                var pass=fromPet?TakeOutput(token):null;
                var row=pass==null?choices[local.SelectedIndex]:FindOutput(pass.Scope,pass.Id);
                clip=RecordedClip.Open(row,pass);
                clip.Check();
                seek.Maximum=clip.Count;
                seek.LargeChange=clip.Rate;
                result.Text="拖动进度条或逐帧查看。暂停后保存当前帧，请先检查敏感内容与遮挡边缘。";
            }catch(Exception ex){clear();result.Text=ex.Message;}
            finally{loading=false;}
            draw();
        };
        local.SelectedIndexChanged+=(o,e)=>controls();
        open.Click+=(o,e)=>load(false);
        take.Click+=(o,e)=>load(true);
        close.Click+=(o,e)=>{clear();result.Text="录屏已关闭。";};
        seek.ValueChanged+=(o,e)=>draw();
        seek.MouseDown+=(o,e)=>{clock.Reset();controls();};
        seek.KeyDown+=(o,e)=>{clock.Reset();controls();};
        prev.Click+=(o,e)=>{clock.Reset();seek.Value--;};
        next.Click+=(o,e)=>{clock.Reset();seek.Value++;};
        zoom.Click+=(o,e)=>{
            actual=!actual;
            canvas.AutoScrollPosition=Point.Empty;
            preview.Dock=actual?DockStyle.None:DockStyle.Fill;
            preview.SizeMode=actual?PictureBoxSizeMode.Normal:PictureBoxSizeMode.Zoom;
            if(actual)preview.SetBounds(0,0,clip.Width,clip.Height);
            controls();
        };
        play.Click+=(o,e)=>{
            if(clock.IsRunning)clock.Reset();
            else{
                if(seek.Value==clip.Count)seek.Value=1;
                if(clip==null)return;
                start=seek.Value;
                clock.Restart();
            }
            controls();
        };
        revoke.Click+=(o,e)=>{
            try{
                UpdateHistory(pending.Scope,rows=>{
                    var item=rows.SingleOrDefault(r=>r.Id==pending.Id);
                    if(item!=null&&item.Gate==pending.Gate)item.Gate=null;
                });
                Revoke(ticket);
                ticket=null;pending=null;
                clear();
                result.Text="已停止未使用的选帧授权，已开始的写入不会撤回。";
            }catch(Exception){result.Text="无法确认撤销，请在原档案撤销交接。";}
        };
        foreach(var button in new[]{direct,issue})button.Click+=(o,e)=>{
            if(clip==null||confirming||clock.IsRunning)return;
            confirming=true;
            try{
                int number=seek.Value;
                clip.Check();
                string summary=scope.Text+"\n"+stats.Text+
                    "\n\n将按原尺寸保存这一帧为 PNG，包含当前画面中的全部可见内容。"+
                    (clip.Pass==null?"\n保存到桌面成果。":"\n只授权给该档案一次，仍按原交接期限。");
                bool accepted=confirm(f,summary);
                // The modal window pumps messages. A revocation can clear
                // this preview while the user is still reading the prompt.
                if(clip==null)return;
                if(!accepted){result.Text="已取消，未写入或授权。";return;}
                clip.Check();
                if(clip.Pass==null){
                    string message=clip.Export(number);
                    result.Text=HistoryWarning+message;
                }else{
                    ticket=IssueScoped(new FrameGrant{Source=clip.Pass,Frame=number},clip.Scope);
                    pending=clip.Pass;
                    clear();
                    result.Text="/tools 录屏取帧 "+ticket;
                }
                result.Focus();result.SelectAll();
            }catch(Exception ex){clear();result.Text=ex.Message;}
            finally{confirming=false;}
        };
        timer.Tick+=(o,e)=>{
            long now=DateTime.UtcNow.Ticks;
            var pass=clip==null?pending:clip.Pass;
            if(pass!=null){
                try{
                    if(now>=checkAt||now>=pass.Expires){
                        RequirePass(pass,FindOutput(pass.Scope,pass.Id));
                        checkAt=now+TimeSpan.TicksPerSecond/2;
                    }
                    time.Text="交接剩余 "+Math.Max(0,(pass.Expires-now)/TimeSpan.TicksPerSecond)+" 秒";
                }catch(Exception){
                    bool issued=pending!=null;
                    ticket=null;pending=null;clear();
                    result.Text=issued?"交接已结束，请核对桌宠最近成果。":"交接已失效，请重新接收。";
                    return;
                }
            }
            if(confirming||!clock.IsRunning)return;
            int number=start+(int)(clock.Elapsed.TotalSeconds*clip.Rate);
            if(number>=clip.Count){number=clip.Count;clock.Reset();controls();}
            seek.Value=number;
        };
        f.Shown+=(o,e)=>{
            try{
                choices.AddRange(History("desktop").Where(r=>r.Format=="avi"));
                foreach(var item in choices)local.Items.Add(item.LocalTime+"    "+item.Id);
                if(choices.Count>0)local.SelectedIndex=0;
                result.Text="仅显示已登记的桌面录屏。桌宠可用 /tools 交给桌面 编号 取得交接码。";
            }catch(Exception ex){result.Text=ex.Message;}
            controls();timer.Start();
        };
        f.FormClosed+=(o,e)=>{timer.Dispose();clear();};
        controls();
        return f;
    }
}
