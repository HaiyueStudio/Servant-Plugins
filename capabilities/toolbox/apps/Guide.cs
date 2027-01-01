using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Xml.Linq;

internal static partial class App {
    // A guide has no file-path, image bytes or window handle on the wire.
    // Each illustration refers to a still-valid receipt in one scope.
    sealed class GuideStep {
        public string Id,Caption,Digest,Gate;
        public long Expires;
        internal void Check(string scope,OutputEntry row){
            if(row==null||Id!=row.Id||row.Format!="png"||row.Digest!=Digest)
                throw new InvalidDataException("截图不在当前成果中或已被替换。");
            if(scope=="desktop"){
                if(Gate!=null||Expires!=0)throw new InvalidDataException("请使用桌面截图。");
            }else RequirePass(new OutputPass{Scope=scope,Id=Id,Gate=Gate,Expires=Expires,Digest=Digest},row);
        }
    }
    sealed class Guide {
        public string Scope,Title;
        public GuideStep[] Steps;
        internal void Validate(string scope){
            if(Scope!=scope||Steps==null||Steps.Length<1||Steps.Length>6||
                Steps.Any(s=>s==null)||Steps.Select(s=>s.Id).Distinct().Count()!=Steps.Length)
                throw new InvalidDataException("请使用同一范围内的 1–6 张不同截图。");
            ValidateLine(Title,80,"文档标题");
            for(int i=0;i<Steps.Length;i++)ValidateLine(Steps[i].Caption,120,"第 "+(i+1)+" 步说明");
        }
        static void ValidateLine(string line,int max,string label){
            if(String.IsNullOrWhiteSpace(line)||line.Length>max||line.Contains("**")||
                line.Any(c=>Char.IsControl(c)||Char.GetUnicodeCategory(c)==System.Globalization.UnicodeCategory.Format||
                    c=='\u2028'||c=='\u2029'))
                throw new InvalidDataException(label+"需为 1–"+max+" 个字的单行纯文本，不含双星号。");
            System.Xml.XmlConvert.VerifyXmlChars(line);
        }
    }
    const int GuideBytes=3840*1024;
    const long GuidePixels=12000000;
    sealed class GuidePhoto {
        internal byte[] Bytes;
        internal int Width,Height;
        internal string Caption;
        internal long Pixels {get{return (long)Width*Height;}}
        internal static GuidePhoto Read(string scope,GuideStep step,OutputEntry row){
            step.Check(scope,row);
            var dir=OutputFolder(scope,false);
            if(dir==null||row.Size<33||row.Size>GuideBytes)throw new InvalidDataException("截图不存在或过大。");
            // Verify the very same snapshot that will be displayed or embedded.
            // Do not reopen a path between checking its digest and reading bytes.
            try{
                byte[] data;
                using(var stream=SingleFile(Path.Combine(dir,row.Name),FileShare.Read)){
                    if(stream.Length!=row.Size)throw new InvalidDataException();
                    data=new BinaryReader(stream).ReadBytes((int)row.Size);
                }
                using(var bytes=new MemoryStream(data,false)){
                    if(data.Length!=row.Size||FileDigest(bytes)!=step.Digest||
                       !data.Take(8).SequenceEqual(new byte[]{137,80,78,71,13,10,26,10})||
                       BitConverter.ToString(data,8,8)!="00-00-00-0D-49-48-44-52")
                        throw new InvalidDataException();
                    int width=System.Net.IPAddress.NetworkToHostOrder(BitConverter.ToInt32(data,16));
                    int height=System.Net.IPAddress.NetworkToHostOrder(BitConverter.ToInt32(data,20));
                    if(width<1||height<1||width>8192||height>8192||(long)width*height>GuidePixels)
                        throw new InvalidDataException();
                    bytes.Position=0;
                    using(var image=Image.FromStream(bytes,false,true)){
                        if(image.RawFormat.Guid!=ImageFormat.Png.Guid||image.Width!=width||image.Height!=height)
                            throw new InvalidDataException();
                    }
                    return new GuidePhoto{Bytes=data,Width=width,Height=height,Caption=step.Caption};
                }
            }catch(Exception){throw new InvalidDataException("无法核对截图。请检查图片是否已移动、替换或损坏。");}
        }
        internal Bitmap Preview(){
            using(var stream=new MemoryStream(Bytes,false))
            using(var image=Image.FromStream(stream,false,true))return new Bitmap(image);
        }
    }

    static List<GuidePhoto> GuidePictures(Guide guide,string scope){
        guide.Validate(scope);
        var rows=History(scope);
        var result=new List<GuidePhoto>();
        foreach(var step in guide.Steps){
            var image=GuidePhoto.Read(scope,step,rows.SingleOrDefault(r=>r.Id==step.Id));
            result.Add(image);
            if(result.Sum(p=>p.Bytes.Length)>GuideBytes||result.Sum(p=>p.Pixels)>GuidePixels)
                throw new InvalidDataException("截图合计不能超过 3.75 MiB 或 1200 万像素，请减少步骤。");
        }
        return result;
    }
    static void CloseGuide(Guide guide,bool revoke){
        UpdateHistory(guide.Scope,rows=>{
            // Win the race against replacement, revocation and replay for
            // ALL illustrations before writing a single byte of the Word file.
            foreach(var step in guide.Steps){
                var row=rows.SingleOrDefault(r=>r.Id==step.Id);
                if(revoke&&(row==null||row.Gate!=step.Gate))continue;
                if(!revoke)step.Check(guide.Scope,row);
                row.Gate=null;
            }
        });
    }
    static string ReceiveGuide(string token,string scope){
        if(scope=="desktop")throw new InvalidDataException("桌宠图文说明需限定档案和项目。");
        var guide=RedeemOnce<Guide>(token,scope);
        if(guide==null||guide.Scope!=scope)throw new InvalidDataException("授权与当前范围不符。");
        return WriteGuide(guide,scope);
    }
    static string WriteGuide(Guide guide,string scope){
        var photos=GuidePictures(guide,scope);
        if(scope!="desktop")CloseGuide(guide,false);
        var blocks=new List<Section>{new Section("Title",guide.Title)};
        int index=0;
        foreach(var photo in photos){
            blocks.Add(new Section("Heading1","步骤 "+(++index)+"    "+photo.Caption));
            blocks.Add(new Section("Normal",""){Picture=photo});
        }
        string path=WriteDraft(new Draft{Title=guide.Title,Paragraphs=blocks},scope);
        ReplyData=new {path=path,format="docx",bytes=new FileInfo(path).Length,steps=index};
        return "已生成 "+index+" 步图文说明\n"+path;
    }
    static XElement EmbedPhoto(ZipArchive zip,XElement links,GuidePhoto photo,int index){
        string key="image"+index,part="media/"+key+".png";
        links.Add(Link(key,"image",part));
        using(var output=zip.CreateEntry("word/"+part,CompressionLevel.NoCompression).Open())
            output.Write(photo.Bytes,0,photo.Bytes.Length);
        XNamespace wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
        XNamespace art="http://schemas.openxmlformats.org/drawingml/2006/main";
        XNamespace pic="http://schemas.openxmlformats.org/drawingml/2006/picture";
        // EMUs. Fit inside A4 margins, leaving room for a title and a wrapped
        // step heading. Keep the native aspect ratio with limited upscaling.
        double scale=Math.Min(14287.5,Math.Min(5680000.0/photo.Width,6020000.0/photo.Height));
        int width=(int)Math.Round(photo.Width*scale),height=(int)Math.Round(photo.Height*scale);
        var shape=new XElement(pic+"pic",new XAttribute(XNamespace.Xmlns+"pic",pic),
            new XElement(pic+"nvPicPr",
                new XElement(pic+"cNvPr",new XAttribute("id",index),new XAttribute("name",key+".png")),
                new XElement(pic+"cNvPicPr",new XElement(art+"picLocks",new XAttribute("noChangeAspect","1")))),
            new XElement(pic+"blipFill",new XElement(art+"blip",new XAttribute(XNamespace.Xmlns+"r",R),
                new XAttribute(R+"embed",key)),new XElement(art+"stretch",new XElement(art+"fillRect"))),
            new XElement(pic+"spPr",
                new XElement(art+"xfrm",new XElement(art+"off",new XAttribute("x",0),new XAttribute("y",0)),
                    new XElement(art+"ext",new XAttribute("cx",width),new XAttribute("cy",height))),
                new XElement(art+"prstGeom",new XAttribute("prst","rect"),new XElement(art+"avLst"))));
        var inline=new XElement(wp+"inline",new XAttribute(XNamespace.Xmlns+"wp",wp),new XAttribute(XNamespace.Xmlns+"a",art),
            new XElement(wp+"extent",new XAttribute("cx",width),new XAttribute("cy",height)),
            new XElement(wp+"docPr",new XAttribute("id",index),new XAttribute("name","步骤 "+index),
                new XAttribute("descr",photo.Caption)),
            new XElement(wp+"cNvGraphicFramePr",new XElement(art+"graphicFrameLocks",new XAttribute("noChangeAspect","1"))),
            new XElement(art+"graphic",new XElement(art+"graphicData",new XAttribute("uri",pic.NamespaceName),shape)));
        return new XElement(W+"p",new XElement(W+"pPr",
            new XElement(W+"spacing",new XAttribute(W+"after",240),new XAttribute(W+"line",240),new XAttribute(W+"lineRule","auto")),
            Val("jc","center")),new XElement(W+"r",new XElement(W+"drawing",inline)));
    }
}
