// Synthetic test process only. No foreground input or system-wide window enumeration.
using System;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Threading.Tasks;

internal partial class Fixture {
    [DllImport("user32.dll",EntryPoint="SendMessageW")]
    static extern IntPtr Deliver(IntPtr window,uint message,IntPtr key,IntPtr point);

    static void Reject(Action action){
        try{action();}
        catch(InvalidDataException){return;}
        throw new Exception("Invalid mask accepted");
    }

    static void MaskTickets(App.Ticket crop,string work){
        var target=crop.Copy();
        var size=new Size(target.Area[0],target.Area[1]);
        target.Masks=new[]{0,0,90,80,112,72,128,80};
        var copy=target.Copy();
        copy.Masks[0]=1;copy.Layout[0]=0;copy.Area[0]=0;
        if(target.Masks[0]!=0||target.Layout[0]==0||target.Area[0]==0)
            throw new Exception("Shared selection data");
        foreach(var invalid in new[]{new int[0], new int[3], new int[36], new[]{0,1,0,9},
            new[]{-1,0,20,20},new[]{301,25,21,8},new[]{Int32.MaxValue,0,2,3},new[]{0,0,Int32.MaxValue,5}}){
            var sample=target.Copy();sample.Masks=invalid;
            Reject(()=>App.MasksFor(sample,size));
        }
        var noArea=target.Copy();noArea.Area=null;
        Reject(()=>App.MasksFor(noArea,size));
        var stale=target.Copy();stale.Layout[6]+=24;
        Reject(()=>App.Issue(stale,"capture",""));
        stale=target.Copy();stale.Layout[2]++;
        Reject(()=>App.Issue(stale,"record","1,4"));
        var full=target.Copy();
        full.Masks=Enumerable.Repeat(new[]{11,11,12,8},8).SelectMany(a=>a).ToArray();
        if(App.MasksFor(full,size).Count!=8)throw new Exception("Eight masks rejected");

        // Fractional view scaling, reversed drag, overhang and exact pixel coverage.
        var view=new Size(377,233);var source=new Size(1001,607);
        var range=App.MaskSelection(view,source,new Point(317,182),new Point(22,19));
        if(App.OnPreview(range,source,view)!=new Rectangle(22,19,295,163))throw new Exception("Scale drift");
        if(App.MaskSelection(view,source,new Point(-20,-30),new Point(900,400))!=new Rectangle(Point.Empty,source))
            throw new Exception("Invalid clamp");
        using(var sample=new Bitmap(source.Width,source.Height,System.Drawing.Imaging.PixelFormat.Format24bppRgb)){
            using(var g=Graphics.FromImage(sample))g.Clear(Color.White);
            App.Redact(sample,new System.Collections.Generic.List<Rectangle>{range});
            for(int x=0;x<source.Width;x++)
                for(int y=0;y<source.Height;y++){
                    bool covered=(long)x*view.Width<317L*source.Width&&(long)(x+1)*view.Width>22L*source.Width
                        &&(long)y*view.Height<182L*source.Height&&(long)(y+1)*view.Height>19L*source.Height;
                    if(sample.GetPixel(x,y).R!=(covered?0:255))throw new Exception("Coverage mismatch");
                }
        }
        foreach(string key in new[]{"maskStill","maskClip","maskStop","maskResize","maskWrong","maskMismatch"}){
            bool movie=key=="maskClip"||key=="maskStop"||key=="maskResize";
            string args=key=="maskClip"?"1,8":movie?"15,10":"";
            var code=App.Issue(target,movie?"record":"capture",args,"whale/studio");
            File.WriteAllText(Path.Combine(work,key+".txt"),code);
        }
        var fullClip=target.Copy();
        fullClip.Area=App.CropSpec(size,new Rectangle(Point.Empty,size));
        fullClip.Masks=new[]{target.Layout[2]+241,target.Layout[3]+110,48,52};
        File.WriteAllText(Path.Combine(work,"changing.txt"),App.Issue(fullClip,"record","2,8","whale/studio"));
        File.WriteAllText(Path.Combine(work,"centers.txt"),(target.Layout[2]+265)+","+(target.Layout[3]+136));
        File.WriteAllText(Path.Combine(work,"maskOld.txt"),App.Issue(target,"capture","","whale/studio"));
        File.WriteAllText(Path.Combine(work,"maskOldFree.txt"),App.Issue(target,"capture",""));
        File.WriteAllText(Path.Combine(work,"privacy-ready.txt"),"PASS fixed pixel masks, layout, limits, fractional scaling");
    }

    static Button Find(Form form,string label){return form.Controls.OfType<Button>().Single(b=>b.Text==label);}
    static void Drag(PictureBox box,int x1,int y1,int x2,int y2){
        if(box.ClientSize!=box.Image.Size)throw new Exception("Unexpected fixture preview dimensions");
        IntPtr start=new IntPtr((y1<<16)|x1),end=new IntPtr((y2<<16)|x2);
        Deliver(box.Handle,513,new IntPtr(1),start);
        Deliver(box.Handle,512,new IntPtr(1),end);
        Deliver(box.Handle,514,IntPtr.Zero,end);
    }
    static async Task EditMask(Form gui,bool cancel,string work){
        Exception failure=null;
        bool done=false;
        using(var timer=new Timer{Interval=70}){
            timer.Tick+=(s,e)=>{
                Form dialog=Application.OpenForms.Cast<Form>().SingleOrDefault(f=>f.Text=="选区与遮挡");
                if(dialog==null)return;
                timer.Stop();
                try{
                    var box=dialog.Controls.OfType<PictureBox>().Single();
                    if(cancel){
                        Find(dialog,"撤销遮挡").PerformClick();
                        Find(dialog,"取消").PerformClick();
                    }else{
                        Drag(box,20,20,23,23);
                        if(Find(dialog,"使用选区").Enabled)throw new Exception("Tiny crop accepted");
                        Drag(box,396,188,16,20);
                        dialog.Controls.OfType<RadioButton>().Single(r=>r.Text=="添加遮挡").Checked=true;
                        Drag(box,120,90,0,0);
                        Drag(box,430,190,405,120);
                        if(Find(dialog,"使用选区").Enabled)throw new Exception("Outside mask accepted");
                        Find(dialog,"撤销遮挡").PerformClick();
                        Drag(box,160,80,288,176);
                        if(!dialog.Controls.OfType<Label>().Any(l=>l.Text.Contains("380 × 168")&&l.Text.Contains("2 / 8")))
                            throw new Exception("Incorrect preview bounds");
                        // Only render this synthetic form, never a desktop rectangle.
                        using(var bitmap=new Bitmap(dialog.Width,dialog.Height)){
                            dialog.DrawToBitmap(bitmap,new Rectangle(Point.Empty,dialog.Size));
                            bitmap.Save(Path.Combine(work,"mask-editor.png"),System.Drawing.Imaging.ImageFormat.Png);
                        }
                        Find(dialog,"使用选区").PerformClick();
                    }
                }catch(Exception err){failure=err;dialog.Close();}
                done=true;
            };
            timer.Start();
            Find(gui,"选区与遮挡").PerformClick();
            for(int i=0;i<80&&!done;i++)await Task.Delay(60);
            if(failure!=null)throw failure;
            if(!done)throw new Exception("Missing picker");
        }
        if(!gui.Controls.OfType<Label>().Any(l=>l.Text.Contains("380 × 168")&&l.Text.Contains("2 处")))
            throw new Exception("Mask selection lost");
    }

    static async Task ExerciseMask(Form gui,TextBox result,string work){
        Find(gui,"授权给桌宠").PerformClick();
        var stale=result.Text.Split(' ')[2];
        await EditMask(gui,false,work);
        if(result.Text!=""||App.Revoke(stale))throw new Exception("Previous unmasked grant still valid");
        await EditMask(gui,true,work);
        Find(gui,"刷新").PerformClick();
        gui.Controls.OfType<ComboBox>().Single(b=>b.Items.Count==1).SelectedIndex=0;
        Find(gui,"授权给桌宠").PerformClick();
        if(!result.Text.StartsWith("/tools 截图 "))throw new Exception("Masked grant missing");
        File.WriteAllText(Path.Combine(work,"masked-ui.txt"),result.Text.Split(' ')[2]);
        Find(gui,"直接执行").PerformClick();
        for(int i=0;i<70&&!Find(gui,"直接执行").Enabled;i++)await Task.Delay(60);
        if(!result.Text.Contains("2 处固定遮挡")||!result.Text.Contains(".png"))
            throw new Exception("Direct masked capture failed "+result.Text);
        File.WriteAllText(Path.Combine(work,"ui-png.txt"),result.Text.Substring(result.Text.IndexOf(work,StringComparison.OrdinalIgnoreCase)));
    }
}
