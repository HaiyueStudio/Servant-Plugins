using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;

internal static partial class App {
    internal const int MaxMasks=8;
    [DllImport("user32.dll")]static extern bool GetClientRect(IntPtr hwnd,out Rect client);
    [DllImport("user32.dll")]static extern bool ClientToScreen(IntPtr hwnd,ref Point origin);
    [DllImport("user32.dll")]static extern uint GetDpiForWindow(IntPtr hwnd);

    // Positions are relative to the captured window. Merely moving it is safe.
    static int[] FrameLayout(IntPtr h){
        // The picker runs in WinForms, while the worker uses physical pixels.
        var context=SetThreadDpiAwarenessContext(new IntPtr(-4));
        if(context==IntPtr.Zero)throw new InvalidOperationException("无法确定窗口像素比例。");
        try{return ReadLayout(h);}
        finally{SetThreadDpiAwarenessContext(context);}
    }
    static int[] ReadLayout(IntPtr h){
        Rect window,client;
        var origin=Point.Empty;
        if(!GetWindowRect(h,out window)||!GetClientRect(h,out client)||!ClientToScreen(h,ref origin))
            throw new InvalidOperationException("无法复核目标窗口布局。");
        int dpi;
        try{dpi=(int)GetDpiForWindow(h);}
        catch(EntryPointNotFoundException){throw new InvalidOperationException("当前系统无法识别窗口缩放。");}
        if(dpi<=0)throw new InvalidOperationException("无法复核目标窗口缩放。");
        return new[]{window.R-window.L,window.B-window.T,origin.X-window.L,origin.Y-window.T,
            client.R-client.L,client.B-client.T,dpi};
    }
    static void VerifyLayout(Ticket t,IntPtr h){
        if(t.Layout!=null&&!t.Layout.SequenceEqual(FrameLayout(h)))
            throw new InvalidDataException("窗口尺寸变化、布局或缩放已改变。请重置范围并重新选择遮挡。");
    }

    // Outward rounding protects every source pixel touched by a scaled drag.
    internal static Rectangle MaskSelection(Size view,Size image,Point a,Point b){
        if(view.Width<=0||view.Height<=0||image.Width<=0||image.Height<=0)throw new InvalidDataException();
        int x1=Math.Max(0,Math.Min(view.Width,Math.Min(a.X,b.X)));
        int y1=Math.Max(0,Math.Min(view.Height,Math.Min(a.Y,b.Y)));
        int x2=Math.Max(0,Math.Min(view.Width,Math.Max(a.X,b.X)));
        int y2=Math.Max(0,Math.Min(view.Height,Math.Max(a.Y,b.Y)));
        if(x1==x2||y1==y2)return Rectangle.Empty;
        return Rectangle.FromLTRB((int)((long)x1*image.Width/view.Width),(int)((long)y1*image.Height/view.Height),
            (int)(((long)x2*image.Width+view.Width-1)/view.Width),
            (int)(((long)y2*image.Height+view.Height-1)/view.Height));
    }

    // Masks use full window coordinates. Crop only after replacing the source pixels.
    internal static List<Rectangle> MasksFor(Ticket t,Size size){
        var masks=new List<Rectangle>();
        if(t.Masks==null)return masks;
        var data=t.Masks;
        if(t.Layout==null||t.Layout.Length!=7||t.Layout[0]!=size.Width||t.Layout[1]!=size.Height||
           t.Area==null||data.Length<4||data.Length>4*MaxMasks||data.Length%4!=0)
            throw new InvalidDataException("遮挡设置无效。请重新选择区域。");
        var crop=BoundsFor(t.Area,size);
        for(int i=0;i<data.Length;i+=4){
            int x=data[i],y=data[i+1],w=data[i+2],h=data[i+3];
            if(x<0||y<0||w<=0||h<=0||x>size.Width-w||y>size.Height-h)
                throw new InvalidDataException("遮挡超出窗口。");
            var r=new Rectangle(x,y,w,h);
            if(!r.IntersectsWith(crop))throw new InvalidDataException("遮挡在输出范围外，请重选。");
            masks.Add(r);
        }
        return masks;
    }

    internal static void Redact(Bitmap image,List<Rectangle> masks){
        if(masks.Count==0)return;
        using(var g=Graphics.FromImage(image)){
            g.PageUnit=GraphicsUnit.Pixel;
            g.CompositingMode=System.Drawing.Drawing2D.CompositingMode.SourceCopy;
            g.FillRectangles(Brushes.Black,masks.ToArray());
        }
    }

    // Older workers compare the operation literally, so a downgrade cannot
    // silently ignore the new fields and save an unmasked image.
    static string ExpectedOp(Ticket t,string op){
        if(t.Masks==null)return op;
        if(op!="capture"&&op!="record")throw new InvalidDataException("此动作不支持遮挡。");
        return op+".mask.v1";
    }
    static void OutputInfo(Ticket t,string path,Size pixels,int frames,int fps,bool stopped){
        // No window title, source geometry or grant leaves the one-shot worker.
        ReplyData=new {path=path,bytes=new FileInfo(path).Length,format=Path.GetExtension(path).TrimStart('.'),
            width=pixels.Width,height=pixels.Height,mask_count=t.Masks==null?0:t.Masks.Length/4,
            frames=frames,fps=fps,stopped_early=stopped};
    }
    static string MaskNote(Ticket t){
        return t.Masks==null?"":" · 含 "+(t.Masks.Length/4)+" 处固定遮挡";
    }
}
