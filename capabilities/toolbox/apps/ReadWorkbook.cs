using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using System.Xml.Linq;

internal static partial class App {
    // A deliberately bounded, values-only reader. Never follow external links,
    // run a formula, resolve a named range or copy an input ZIP part to output.
    sealed class SheetReader {
        internal bool Calendar1904;
        internal string[] Strings=new string[0];
        internal string[] Styles=new[]{"number"};
        internal int Cells;
        internal int Remaining=500000;
        internal static string Plain(XElement item){
            if(item==null)return "";
            string value=String.Concat(item.Elements().Select(n=>n.Name==X+"t"?n.Value:
                n.Name==X+"r"?String.Concat(n.Elements(X+"t").Select(t=>t.Value)):""));
            // Decode OOXML escapes once. An escaped underscore remains literal.
            value=Regex.Replace(value,@"_x([0-9A-Fa-f]{4})_",m=>
                ((char)Int32.Parse(m.Groups[1].Value,NumberStyles.HexNumber,Invariant)).ToString());
            System.Xml.XmlConvert.VerifyXmlChars(value);
            if(value.Length>4096)throw new InvalidDataException("单元格超过 4096 字。");
            return value;
        }
        internal void ReadStyles(XElement styles){
            var codes=styles.Elements(X+"numFmts").Elements(X+"numFmt")
                .ToDictionary(n=>(int)n.Attribute("numFmtId"),n=>(string)n.Attribute("formatCode")??"");
            Styles=styles.Elements(X+"cellXfs").Elements(X+"xf").Select(xf=>{
                int id=(int?)xf.Attribute("numFmtId")??0;
                if(id==9||id==10)return "percent";
                if(id>=14&&id<=17||id==22)return "date";
                if(id>=18&&id<=21||id>=45&&id<=47)return "time";
                if(id>=0&&id<=13||id>=37&&id<=44||id==48||id==49)return "number";
                string format;
                if(!codes.TryGetValue(id,out format)||format.Length>256||format.Contains(";;;"))return "unsupported";
                string plain=Regex.Replace(format.ToLowerInvariant(),@"""[^""]*""|\\.|\[[^\]]*\]","");
                if(Regex.IsMatch(plain,"[yd]"))return "date";
                if(Regex.IsMatch(plain,"[hms]"))return "time";
                if(plain.Contains("%"))return "percent";
                return plain.Contains("0")||plain.Contains("#")?"number":"unsupported";
            }).ToArray();
        }
        Entry Cell(XElement cell){
            if(++Cells>50000)throw new InvalidDataException("可见数据最多 50000 个单元格。");
            var formula=cell.Element(X+"f");
            if(cell.Attribute("cm")!=null||formula!=null&&((string)formula.Attribute("t")=="array"||
                (string)formula.Attribute("t")=="dataTable"||formula.Attribute("ref")!=null))
                throw new InvalidDataException("不读取跨单元格公式或动态数组。");
            if(formula!=null)return new Entry("［公式已略］");
            string type=(string)cell.Attribute("t")??"n";
            string value=(string)cell.Element(X+"v")??"";
            if(type=="inlineStr")return new Entry(Plain(cell.Element(X+"is")));
            if(value.Length==0)return new Entry("");
            if(type=="s"){
                int i;
                if(!int.TryParse(value,NumberStyles.None,Invariant,out i)||i>=Strings.Length)
                    throw new InvalidDataException("共享字符串索引错误。");
                return new Entry(Strings[i]);
            }
            if(type=="b"&&(value=="0"||value=="1"))return new Entry(value=="1"?"TRUE":"FALSE");
            if(type=="e")return new Entry("［错误值已略］");
            if(type=="d"){
                DateTime date;
                if(!DateTime.TryParseExact(value,new[]{"yyyy-MM-dd","yyyy-MM-dd'T'HH:mm:ss","yyyy-MM-dd'T'HH:mm:ss.FFFFFFF"},
                    Invariant,DateTimeStyles.None,out date)||date.Year<1901)throw new InvalidDataException("不支持此日期。");
                return AsDate(date);
            }
            if(type!="n")throw new InvalidDataException("不支持此单元格类型。");
            int style=(int?)cell.Attribute("s")??0;
            if(style<0||style>=Styles.Length||Styles[style]=="unsupported")
                throw new InvalidDataException("不支持此数字格式。");
            decimal number;
            if(value.Length>64||!decimal.TryParse(value,NumberStyles.Float,Invariant,out number)||
               Math.Abs(number)>=1000000000000000m||decimal.Round(number,12)!=number||
               number==0&&Regex.IsMatch(value.Split('e','E')[0],"[1-9]"))
                throw new InvalidDataException("数字过大或精度过高，无法安全汇总。");
            if(Styles[style]=="date"){
                if(Calendar1904)number+=1462;
                if(number<367||number>=2958466)throw new InvalidDataException("只支持 1901–9999 年日期。");
                return AsDate(DateTime.FromOADate((double)number));
            }
            if(Styles[style]=="time"){
                if(number<0||number>=1)throw new InvalidDataException("只支持日内时间。");
                return new Entry(TimeSpan.FromDays((double)number).ToString(@"hh\:mm\:ss\.fff",Invariant));
            }
            if(number.ToString("0.############",Invariant).Replace(".","").TrimStart('-','0').Length>15)
                throw new InvalidDataException("单元格数值超过 Excel 的 15 位精度。");
            return new Entry(number,Styles[style]=="percent"?FormatKind.Percent:FormatKind.Number);
        }
        static Entry AsDate(DateTime date){
            if(date.TimeOfDay==TimeSpan.Zero)return new Entry((decimal)date.ToOADate(),FormatKind.Date);
            return new Entry(date.ToString("yyyy-MM-dd HH:mm:ss.fff",Invariant)){Day=(decimal)date.Date.ToOADate()};
        }
        internal Table Read(XElement page){
            var data=page.Element(X+"sheetData");
            if(page.Name!=X+"worksheet"||data==null||page.Element(X+"sheetProtection")!=null||
                page.Descendants(X+"mergeCell").Any()||page.Descendants(X+"col").Any(n=>(bool?)n.Attribute("hidden")==true||(double?)n.Attribute("width")==0)||
                page.Elements(X+"sheetFormatPr").Any(n=>(bool?)n.Attribute("zeroHeight")==true))
                throw new InvalidDataException("暂不处理合并单元格、隐藏列、默认隐藏行或受保护的表格。");
            int last=0,width=0;
            var table=new Table();
            foreach(var row in data.Elements(X+"row")){
                int line=(int?)row.Attribute("r")??0;
                if(line<=last||line>1048576)throw new InvalidDataException("工作表行号无效。");
                last=line;
                if((bool?)row.Attribute("hidden")==true||(double?)row.Attribute("ht")==0){
                    if(row.Descendants(X+"f").Any(n=>n.Attribute("ref")!=null))
                        throw new InvalidDataException("隐藏行含跨单元格公式。");
                    continue;
                }
                var cells=new Entry[26];
                int used=0;
                foreach(var cell in row.Elements(X+"c")){
                    string id=(string)cell.Attribute("r")??"";
                    int index=id.Length==0?-1:id[0]-'A';
                    if(index<used||index>=26||id!=Address(index,line))
                        throw new InvalidDataException("需要按顺序排列的 A–Z 列，不能有重复坐标。");
                    var entry=Cell(cell);
                    Remaining-=entry.Label.Length;
                    if(Remaining<0)throw new InvalidDataException("可见数据合计超过 50 万字。");
                    cells[index]=entry;used=index+1;
                }
                if(!cells.Any(c=>c!=null&&!String.IsNullOrWhiteSpace(c.Label)))continue;
                if(width==0){
                    width=used;
                    if(cells.Take(width).Any(c=>c==null||String.IsNullOrWhiteSpace(c.Label)||c.Label.Length>80||
                          c.Label.Any(Char.IsControl)||c.Label=="［公式已略］"||c.Label=="［错误值已略］"))
                        throw new InvalidDataException("首个可见行需要从 A 列开始的连续短表头。");
                }
                if(used>width)throw new InvalidDataException("数据比表头多，请核对第一行。");
                if(table.Rows.Count>2000)throw new InvalidDataException("单页最多 2000 行数据。");
                table.Rows.Add(cells.Take(width).Select(c=>c??new Entry("")).ToArray());
            }
            return table;
        }
    }
    static void ReadWorkbook(Dictionary<string,byte[]> parts,ReadingSource result){
        var book=XmlPart(parts["xl/workbook.xml"]);
        if(book.Name!=X+"workbook"||book.Elements(X+"workbookProtection").Any(v=>v.HasAttributes||v.HasElements))
            throw new InvalidDataException("不支持受保护的工作簿。");
        var reader=new SheetReader{Calendar1904=book.Elements(X+"workbookPr").Any(v=>(bool?)v.Attribute("date1904")==true)};
        var links=XmlPart(parts["xl/_rels/workbook.xml.rels"]).Elements(Rel+"Relationship")
            .ToDictionary(n=>(string)n.Attribute("Id"));
        var used=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach(var link in links.Values){
            string type=(string)link.Attribute("Type");
            if(type!=R.NamespaceName+"/styles"&&type!=R.NamespaceName+"/sharedStrings")continue;
            string path=BookTarget(link);
            if(!used.Add(type))throw new InvalidDataException("重复的样式或字符串索引。");
            if(type==R.NamespaceName+"/styles")reader.ReadStyles(XmlPart(parts[path]));
            else reader.Strings=XmlPart(parts[path]).Elements(X+"si").Select(SheetReader.Plain).ToArray();
        }
        foreach(var sheet in book.Elements(X+"sheets").Elements(X+"sheet")){
            var link=links[(string)sheet.Attribute(R+"id")];
            var target=BookTarget(link);
            if(!used.Add(target))throw new InvalidDataException("工作表引用重复。");
            if(((string)sheet.Attribute("state")??"visible")!="visible")continue;
            if((string)link.Attribute("Type")!=R.NamespaceName+"/worksheet"||
                !target.StartsWith("xl/worksheets/",StringComparison.Ordinal))
                throw new InvalidDataException("只支持普通工作表。");
            string name=(string)sheet.Attribute("name");
            if(String.IsNullOrWhiteSpace(name)||name.Length>31||DisplayLine(name)!=name)
                throw new InvalidDataException("工作表名称无效。");
            var table=reader.Read(XmlPart(parts[target]));
            if(table.Rows.Count>0)result.Tables.Add(name,table);
        }
        if(result.Tables.Count==0)throw new InvalidDataException("没有可用的可见工作表。");
    }
    static string BookTarget(XElement link){
        string relative=(string)link.Attribute("Target")??"";
        string path=relative.StartsWith("/",StringComparison.Ordinal)?relative.Substring(1):"xl/"+relative;
        if(!path.StartsWith("xl/",StringComparison.Ordinal)||path.Contains("..")||!path.EndsWith(".xml",StringComparison.Ordinal))
            throw new InvalidDataException("不支持该工作表引用。");
        return path;
    }
}
