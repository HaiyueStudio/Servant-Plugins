using System;
using System.IO;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;
using System.Text;
using System.Collections.Generic;

// AVI 1.0, one Motion JPEG stream. File is promoted only after writing idx1.
internal sealed class Movie {
    readonly BinaryWriter b;
    long Position {get{return b.BaseStream.Position;}}
    Movie(Stream file){ b=new BinaryWriter(file,Encoding.ASCII,true); }
    void Four(string code){ b.Write(Encoding.ASCII.GetBytes(code)); }
    void Numbers(params int[] words){foreach(int v in words)b.Write(v);}
    void Block(string tag,Action contents){
        Four(tag);long mark=Position;b.Write(0);
        contents();
        int size=checked((int)(Position-mark-4));
        b.BaseStream.Position=mark;b.Write(size);b.BaseStream.Position+=size;
        if((size&1)!=0)b.Write((byte)0);
    }
    const int fps=8, count=5*fps;
    internal static void Record(Stream file,Func<Bitmap> capture){
        using(var initial=capture()){
            new Movie(file).Write(initial,capture);
        }
    }
    void Write(Bitmap image,Func<Bitmap> capture){
        int w=image.Width,h=image.Height,bytes=3*w*h;
        if(w>8192||h>8192)throw new InvalidDataException("窗口过大。");
        var sizes=new List<int>();var offsets=new List<int>();
        Block("RIFF",()=>{
            Four("AVI ");
            Block("LIST",()=>{
                Four("hdrl");
                Block("avih",()=>Numbers(1000000/fps,bytes*fps,0,16,count,0,1,bytes,w,h,0,0,0,0));
                Block("LIST",()=>{
                    Four("strl");
                    Block("strh",()=>{
                        Four("vids");Four("MJPG");Numbers(0,0,0,1,fps,0,count,bytes,-1,0,0,(h<<16)|w);
                    });
                    Block("strf",()=>{
                        Numbers(40,w,h,1+(24<<16));Four("MJPG");Numbers(bytes,0,0,0,0);
                    });
                });
            });
            Block("LIST",()=>{
                long origin=Position;Four("movi");
                var clock=Stopwatch.StartNew();
                for(int i=0;i<count;i++){
                    int wait=i*1000/fps-(int)clock.ElapsedMilliseconds;
                    if(wait>0)Thread.Sleep(wait);
                    if(wait < -800)throw new InvalidOperationException("窗口捕获过慢，已停止。");
                    using(var frame=i==0?(Bitmap)image.Clone():capture()){
                        if(frame.Width!=w||frame.Height!=h)throw new InvalidOperationException("录制期间窗口尺寸变化。");
                        using(var jpeg=new MemoryStream()){
                            frame.Save(jpeg,ImageFormat.Jpeg);
                            sizes.Add((int)jpeg.Length);offsets.Add((int)(Position-origin));
                            Block("00dc",()=>b.Write(jpeg.GetBuffer(),0,(int)jpeg.Length));
                            if(Position>160*1024*1024)throw new InvalidDataException("录制超过 160 MB");
                        }
                    }
                }
            });
            Block("idx1",()=>{
                for(int i=0;i<count;i++){Four("00dc");Numbers(16,offsets[i],sizes[i]);}
            });
        });
        b.Flush();
    }
}
