using System;
using System.IO;
using System.Drawing;
using System.Drawing.Imaging;
using System.Linq;
using System.Text;

internal static partial class App {
    // Only the single-stream AVI layout emitted by Movie.Write is accepted.
    // Read by index on the same locked handle that passed the receipt check.
    sealed class RecordedClip : IDisposable {
        readonly BinaryReader input;
        int[] offsets, lengths;
        internal readonly int Width, Height, Rate, Count;
        internal readonly OutputEntry Item;
        internal readonly OutputPass Pass;
        internal string Scope {get{return Pass==null?"desktop":Pass.Scope;}}
        internal static RecordedClip Open(OutputEntry item,OutputPass pass){
            if(item==null||item.Format!="avi")throw new InvalidDataException("请选择已登记的录屏。");
            string scope=pass==null?"desktop":pass.Scope;
            var current=FindOutput(scope,item.Id);
            if(pass!=null)RequirePass(pass,current);
            if(item.Name!=current.Name||item.Digest!=current.Digest)throw new InvalidDataException("录屏记录已变化。");
            try{
                var file=SingleFile(Path.Combine(OutputFolder(scope,false),item.Name),FileShare.Read);
                try{
                    Require(file.Length==item.Size&&FileDigest(file)==item.Digest);
                    file.Position=0;
                    return new RecordedClip(file,item,pass);
                }catch{file.Dispose();throw;}
            }catch(Exception){
                throw new InvalidDataException("无法核对录屏文件、帧索引或尺寸。仅支持窗口助手保存的完整 AVI。");
            }
        }
        static void Require(bool ok){
            if(!ok)throw new InvalidDataException("录屏数据与索引不一致。");
        }
        void Tag(string name){Require(input.ReadBytes(4).SequenceEqual(Encoding.ASCII.GetBytes(name)));}
        void Match(params int[] fields){foreach(int value in fields)Require(input.ReadInt32()==value);}
        RecordedClip(FileStream file,OutputEntry item,OutputPass pass){
            input=new BinaryReader(file);
            Item=item;Pass=pass;
            Tag("RIFF");Match(checked((int)file.Length-8));Tag("AVI ");
            Tag("LIST");Match(192);Tag("hdrl");Tag("avih");Match(56);
            int period=input.ReadInt32(),bandwidth=input.ReadInt32();
            Match(0,16);
            Count=input.ReadInt32();Match(0,1);
            int bytes=input.ReadInt32();
            Width=input.ReadInt32();Height=input.ReadInt32();
            Require(Width>0&&Height>0&&Width<=8192&&Height<=8192&&
                (long)Width*Height<=9000000&&bytes==3*Width*Height);
            Match(0,0,0,0);
            Tag("LIST");Match(116);Tag("strl");
            Tag("strh");Match(56);Tag("vids");Tag("MJPG");Match(0,0,0,1);
            Rate=input.ReadInt32();
            Require(Rate>=4&&Rate<=15&&Count>0&&Count<=30*Rate&&
                period==1000000/Rate&&bandwidth==bytes*Rate);
            Match(0,Count,bytes,-1,0,0,(Height<<16)|Width);
            Tag("strf");Match(40,40,Width,Height,1+(24<<16));Tag("MJPG");Match(bytes,0,0,0,0);
            Tag("LIST");
            int movieBytes=input.ReadInt32();
            long origin=file.Position;
            Require(movieBytes>4&&origin+movieBytes+8+16*Count==file.Length);
            Tag("movi");
            offsets=new int[Count];lengths=new int[Count];
            for(int i=0;i<Count;i++){
                offsets[i]=checked((int)file.Position);
                Tag("00dc");
                int size=input.ReadInt32();
                Require(size>=16&&size<=36*1024*1024&&file.Position+size+(size&1)<=origin+movieBytes);
                lengths[i]=size;
                file.Position+=size;
                if((size&1)!=0)Require(input.ReadByte()==0);
            }
            Require(file.Position==origin+movieBytes);
            Tag("idx1");Match(Count*16);
            for(int i=0;i<Count;i++){
                Tag("00dc");Match(16,checked((int)(offsets[i]-origin)),lengths[i]);
            }
            Require(file.Position==file.Length);
        }
        static int Big(byte[] b,int n){return (b[n]<<8)|b[n+1];}
        // Validate dimensions before asking GDI+ to allocate a decoded bitmap.
        void CheckJpeg(byte[] b){
            Require(b.Length>=16&&Big(b,0)==0xffd8&&Big(b,b.Length-2)==0xffd9);
            bool size=false;
            for(int n=2;n+4<=b.Length;){
                int marker=Big(b,n),len=Big(b,n+2);
                Require(len>=2&&n+2+len<=b.Length);
                if(marker==0xffda){Require(size);return;}
                if(marker==0xffc0){
                    Require(!size&&len==17&&b[n+4]==8&&Big(b,n+5)==Height&&Big(b,n+7)==Width&&b[n+9]==3);
                    size=true;
                }else Require(marker==0xffe0||marker==0xffdb||marker==0xffc4);
                n+=2+len;
            }
            throw new InvalidDataException("缺少录屏图像。");
        }
        internal void Check(){
            var current=FindOutput(Scope,Item.Id);
            if(Pass!=null)RequirePass(Pass,current);
            Require(current.Name==Item.Name&&current.Digest==Item.Digest);
        }
        internal Bitmap Draw(int number){
            Require(number>=1&&number<=Count);
            int index=number-1;
            input.BaseStream.Position=offsets[index]+8;
            var bytes=input.ReadBytes(lengths[index]);
            Require(bytes.Length==lengths[index]);
            CheckJpeg(bytes);
            using(var stream=new MemoryStream(bytes,false))
            using(var image=Image.FromStream(stream,false,true)){
                Require(image.RawFormat.Guid==ImageFormat.Jpeg.Guid&&image.Width==Width&&image.Height==Height);
                return new Bitmap(image);
            }
        }
        internal string Export(int number){
            using(var bitmap=Draw(number)){
                if(Pass==null)Check();
                else UpdateHistory(Scope,rows=>{
                    var item=rows.SingleOrDefault(r=>r.Id==Item.Id);
                    if(item==null)throw new InvalidDataException("录屏已移出最近成果。");
                    RequirePass(Pass,item);
                    item.Gate=null;
                });
                var path=Save(Scope,".png",stream=>bitmap.Save(stream,ImageFormat.Png));
                ReplyData=new {path=path,format="png",bytes=new FileInfo(path).Length,
                    width=Width,height=Height,frame=number,frames=Count,fps=Rate};
                return "已将第 "+number+" 帧保存为截图  "+path;
            }
        }
        public void Dispose(){input.Dispose();}
    }
    sealed class FrameGrant {
        public OutputPass Source{get;set;}
        public int Frame{get;set;}
    }
    static string ReceiveFrame(string token,string scope){
        if(scope=="desktop")throw new InvalidDataException("请在窗口助手中直接保存。");
        var grant=RedeemOnce<FrameGrant>(token,scope);
        if(grant==null||grant.Source==null||grant.Source.Scope!=scope)
            throw new InvalidDataException("录屏授权范围不符。");
        var item=FindOutput(scope,grant.Source.Id);
        using(var clip=RecordedClip.Open(item,grant.Source))return clip.Export(grant.Frame);
    }
}
