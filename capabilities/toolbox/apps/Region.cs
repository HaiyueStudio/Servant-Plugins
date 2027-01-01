using System;
using System.IO;
using System.Linq;
using System.Drawing;
using System.Windows.Forms;
using System.Threading.Tasks;
using System.Runtime.InteropServices;

internal static partial class App {
    [DllImport("user32.dll")]static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);

    // Selection uses only the authorized window's in-memory preview. A resized source invalidates the rectangle.
    internal static Rectangle Selection(Size view,Size image,Point a,Point b){
        if(view.Width<=0||view.Height<=0||image.Width<=0||image.Height<=0)throw new InvalidDataException();
        Func<int,int,int,int> pixel=(value,max,dst)=>(int)((long)Math.Max(0,Math.Min(max,value))*dst/max);
        int x1=pixel(a.X,view.Width,image.Width),x2=pixel(b.X,view.Width,image.Width);
        int y1=pixel(a.Y,view.Height,image.Height),y2=pixel(b.Y,view.Height,image.Height);
        return Rectangle.FromLTRB(Math.Min(x1,x2),Math.Min(y1,y2),Math.Max(x1,x2),Math.Max(y1,y2));
    }
    internal static Rectangle BoundsFor(int[] area,Size current){
        if(area==null)return new Rectangle(Point.Empty,current);
        if(area.Length!=6||area[0]!=current.Width||area[1]!=current.Height)
            throw new InvalidDataException("目标尺寸变化，请重新选择区域。");
        if(area[2]<0||area[3]<0||area[4]<8||area[5]<8||
                area[2]>current.Width-area[4]||area[3]>current.Height-area[5])
            throw new InvalidDataException("所选区域超出窗口。");
        return new Rectangle(area[2],area[3],area[4],area[5]);
    }
    internal static int[] CropSpec(Size size,Rectangle r){
        var area=new[]{size.Width,size.Height,r.Left,r.Top,r.Width,r.Height};
        BoundsFor(area,size);
        return area;
    }
    internal static Bitmap Preview(Ticket source){
        var copy=source.Copy();
        copy.Area=null;
        copy.Masks=null;
        copy.Until=DateTime.UtcNow.AddSeconds(8).Ticks;
        var context=IntPtr.Zero;
        try {
            try{context=SetThreadDpiAwarenessContext(new IntPtr(-4));}catch(EntryPointNotFoundException){}
            if(source.Masks==null)copy.Layout=FrameLayout(copy.Check());
            else if(copy.Layout==null)throw new InvalidDataException("请重置范围再重新选择。");
            var image=Capture(copy);
            source.Layout=copy.Layout;
            return image;
        }finally{
            if(context!=IntPtr.Zero)SetThreadDpiAwarenessContext(context);
        }
    }
    static async Task<Bitmap> GetPreview(Ticket source){
        var fetch=Task.Run(()=>Preview(source));
        if(await Task.WhenAny(fetch,Task.Delay(3000))==fetch)return await fetch;
        Discard(fetch);
        throw new TimeoutException("预览超时，请换一个窗口或稍后重试。");
    }
    static async void Discard(Task<Bitmap> pending){
        try{using(await pending){}}catch(Exception){}
    }
    // Draw a conservative inner rectangle. Never promise more covered pixels
    // than are replaced by the full-resolution worker.
    internal static Rectangle OnPreview(Rectangle r,Size image,Size view){
        int x=(int)(((long)r.Left*view.Width+image.Width-1)/image.Width);
        int y=(int)(((long)r.Top*view.Height+image.Height-1)/image.Height);
        int right=(int)((long)r.Right*view.Width/image.Width);
        int bottom=(int)((long)r.Bottom*view.Height/image.Height);
        return Rectangle.FromLTRB(x,y,Math.Max(x,right),Math.Max(y,bottom));
    }
    static bool PickRegion(Form owner,Bitmap image,Ticket target){
        var screen=Screen.FromControl(owner).WorkingArea;
        double scale=Math.Min(1.0,Math.Min(Math.Min(1100,screen.Width-90)/(double)image.Width,
            Math.Min(720,screen.Height-255)/(double)image.Height));
        if(scale<=0.01||screen.Width<660)throw new InvalidOperationException("预览区域太小。");
        int w=Math.Max(1,(int)(image.Width*scale)),h=Math.Max(1,(int)(image.Height*scale));
        var whole=new Rectangle(Point.Empty,image.Size);
        var chosen=BoundsFor(target.Area,image.Size);
        var masks=MasksFor(target,image.Size);
        using(var dialog=new Form{Text="选区与遮挡",StartPosition=FormStartPosition.CenterParent,
              FormBorderStyle=FormBorderStyle.FixedDialog,ClientSize=new Size(Math.Max(w,600)+32,h+174),
              MaximizeBox=false,MinimizeBox=false,BackColor=owner.BackColor,Font=owner.Font}){
            int width=dialog.ClientSize.Width;
            Place(dialog,new RadioButton{Checked=true},16,13,100,34,"框选范围");
            var maskMode=Place(dialog,new RadioButton(),121,13,106,34,"添加遮挡");
            var undo=ButtonAt(dialog,"撤销遮挡",width-245,9,108);
            var full=ButtonAt(dialog,"全窗范围",width-125,9,109);
            var box=Place(dialog,new PictureBox{SizeMode=PictureBoxSizeMode.StretchImage,Image=image,
                Cursor=Cursors.Cross,AccessibleName="当前窗口预览"},(width-w)/2,60,w,h,"");
            var size=Place(dialog,new Label(),16,h+77,width-260,47,"");
            var apply=ButtonAt(dialog,"使用选区",width-241,h+76,109);
            var cancel=ButtonAt(dialog,"取消",width-120,h+76,104);
            Place(dialog,new Label(),16,h+130,width-30,36,"黑块固定在窗口坐标。滚动或内容移动可能露出信息，请留出余量。");
            cancel.DialogResult=DialogResult.Cancel;
            dialog.CancelButton=cancel;
            bool dragging=false,adding=false;
            Point first=Point.Empty;
            Rectangle pending=Rectangle.Empty;
            Action update=()=>{
                bool canAdd=masks.Count<MaxMasks;
                var region=dragging&&!adding?pending:chosen;
                string mode=maskMode.Checked?(canAdd?"拖动添加黑块":"遮挡已满，请先撤销"):"拖动选择输出范围";
                bool inside=masks.All(r=>r.IntersectsWith(chosen));
                bool valid=chosen.Width>=8&&chosen.Height>=8;
                if(!inside)mode="遮挡在范围外，请扩大范围或撤销遮挡";
                if(!valid)mode="请重新框选，宽高至少为 8 像素";
                size.Text=String.Format("{0} × {1} 像素    遮挡 {2} / {3}\n{4}",region.Width,region.Height,masks.Count,MaxMasks,mode);
                undo.Enabled=!dragging&&masks.Count>0;
                full.Enabled=!dragging&&chosen!=whole;
                apply.Enabled=!dragging&&valid&&inside;
                box.Invalidate();
            };
            Action<Point> move=p=>{
                pending=adding?MaskSelection(box.ClientSize,image.Size,first,p):
                    Selection(box.ClientSize,image.Size,first,p);
                update();
            };
            maskMode.CheckedChanged+=(o,e)=>update();
            undo.Click+=(o,e)=>{masks.RemoveAt(masks.Count-1);update();};
            full.Click+=(o,e)=>{chosen=whole;update();};
            box.MouseDown+=(o,e)=>{
                if(e.Button!=MouseButtons.Left||dragging)return;
                adding=maskMode.Checked;
                if(adding&&masks.Count==MaxMasks)return;
                dragging=true;box.Capture=true;first=e.Location;move(first);
            };
            box.MouseMove+=(o,e)=>{if(dragging)move(e.Location);};
            box.MouseCaptureChanged+=(o,e)=>{
                if(dragging&&!box.Capture){dragging=false;update();}
            };
            box.MouseUp+=(o,e)=>{
                if(!dragging||e.Button!=MouseButtons.Left)return;
                move(e.Location);
                if(adding){
                    if(pending.Width>0&&pending.Height>0)masks.Add(pending);
                }else chosen=pending;
                dragging=false;box.Capture=false;update();
            };
            box.Paint+=(o,e)=>{
                var view=box.ClientSize;
                foreach(var r in masks)e.Graphics.FillRectangle(Brushes.Black,OnPreview(r,image.Size,view));
                if(dragging&&adding)e.Graphics.FillRectangle(Brushes.Black,OnPreview(pending,image.Size,view));
                var selected=OnPreview(dragging&&!adding?pending:chosen,image.Size,view);
                var state=e.Graphics.Save();
                e.Graphics.ExcludeClip(selected);
                using(var shade=new SolidBrush(Color.FromArgb(160,20,35,50)))e.Graphics.FillRectangle(shade,box.ClientRectangle);
                e.Graphics.Restore(state);
                using(var pen=new Pen(Color.Aquamarine,2))e.Graphics.DrawRectangle(pen,selected);
            };
            apply.Click+=(o,e)=>{
                if(target.Masks!=null&&masks.Count==0&&MessageBox.Show(dialog,
                    "本次已移除所有遮挡，仍要使用这个范围？","移除遮挡",
                    MessageBoxButtons.OKCancel,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.OK)return;
                target.Area=CropSpec(image.Size,chosen);
                target.Masks=masks.Count==0?null:masks.SelectMany(r=>new[]{r.X,r.Y,r.Width,r.Height}).ToArray();
                dialog.DialogResult=DialogResult.OK;
            };
            update();
            return dialog.ShowDialog(owner)==DialogResult.OK;
        }
    }
}
