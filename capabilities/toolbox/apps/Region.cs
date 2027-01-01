using System;
using System.IO;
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
        copy.Until=DateTime.UtcNow.AddSeconds(8).Ticks;
        var context=IntPtr.Zero;
        try {
            try{context=SetThreadDpiAwarenessContext(new IntPtr(-4));}catch(EntryPointNotFoundException){}
            return Capture(copy);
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
    static bool PickRegion(Form owner,Bitmap image,Ticket target){
        var screen=Screen.FromControl(owner).WorkingArea;
        double scale=Math.Min(1.0,Math.Min(Math.Min(1100,screen.Width-90)/(double)image.Width,
            Math.Min(720,screen.Height-230)/(double)image.Height));
        if(scale<=0.01)throw new InvalidOperationException("预览区域太小。");
        int w=Math.Max(1,(int)(image.Width*scale)),h=Math.Max(1,(int)(image.Height*scale));
        using(var dialog=new Form{Text="在窗口预览上拖动以选择区域",StartPosition=FormStartPosition.CenterParent,
              FormBorderStyle=FormBorderStyle.FixedDialog,ClientSize=new Size(Math.Max(w,450)+32,h+90),
              MaximizeBox=false,MinimizeBox=false,BackColor=owner.BackColor,Font=owner.Font}){
            var box=Place(dialog,new PictureBox{SizeMode=PictureBoxSizeMode.StretchImage,Image=image,
                Cursor=Cursors.Cross},16,12,w,h,"");
            var size=Place(dialog,new Label(),16,h+36,200,44,"从一角拖到另一角");
            var apply=ButtonAt(dialog,"使用选区",dialog.ClientSize.Width-229,h+32,103);
            var cancel=ButtonAt(dialog,"取消",dialog.ClientSize.Width-112,h+32,96);
            cancel.DialogResult=DialogResult.Cancel;
            dialog.CancelButton=cancel;
            apply.Enabled=false;
            bool dragging=false;
            Point first=Point.Empty,last=Point.Empty;
            Rectangle chosen=Rectangle.Empty;
            Action<Point> update=p=>{
                last=p;chosen=Selection(box.ClientSize,image.Size,first,last);
                size.Text=String.Format("{0} × {1} 像素",chosen.Width,chosen.Height);
                apply.Enabled=chosen.Width>=8&&chosen.Height>=8;
                box.Invalidate();
            };
            box.MouseDown+=(o,e)=>{
                if(e.Button!=MouseButtons.Left)return;
                dragging=true;box.Capture=true;first=e.Location;update(first);
            };
            box.MouseMove+=(o,e)=>{if(dragging)update(e.Location);};
            box.MouseUp+=(o,e)=>{if(dragging){update(e.Location);dragging=false;box.Capture=false;}};
            box.Paint+=(o,e)=>{
                var selected=Selection(box.ClientSize,box.ClientSize,first,last);
                if(selected.Width==0||selected.Height==0)return;
                var state=e.Graphics.Save();
                e.Graphics.ExcludeClip(selected);
                using(var shade=new SolidBrush(Color.FromArgb(145,10,30,45)))e.Graphics.FillRectangle(shade,box.ClientRectangle);
                e.Graphics.Restore(state);
                using(var pen=new Pen(Color.Aquamarine,2))e.Graphics.DrawRectangle(pen,selected);
            };
            apply.Click+=(o,e)=>{target.Area=CropSpec(image.Size,chosen);dialog.DialogResult=DialogResult.OK;};
            return dialog.ShowDialog(owner)==DialogResult.OK;
        }
    }
}
