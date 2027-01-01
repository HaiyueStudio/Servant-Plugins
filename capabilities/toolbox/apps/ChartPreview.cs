using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using System.Windows.Forms;

internal static partial class App {
    // A data preview, independent of Excel installation and chart layout engines.
    sealed class ChartPreview:Control {
        Draft draft;
        readonly Font heading,small;
        readonly ToolTip detail=new ToolTip();
        readonly Color ink=Color.FromArgb(39,59,75),text=Color.FromArgb(80,99,114);
        const int LeftMargin=89;
        int selected=-1;
        internal ChartPreview(Font regular){
            Font=regular;
            heading=new Font(regular.FontFamily,12,FontStyle.Bold);
            small=new Font(regular.FontFamily,9);
            DoubleBuffered=true;ResizeRedraw=true;Visible=false;
            BackColor=Color.White;
            AccessibleName="图表预览";
            detail.InitialDelay=150;
        }
        protected override void Dispose(bool disposing){
            if(disposing){heading.Dispose();small.Dispose();detail.Dispose();}
            base.Dispose(disposing);
        }
        internal void Display(Draft current){
            draft=current;
            selected=-1;detail.RemoveAll();
            AccessibleDescription=current==null?"":ChartSummary(current.Grid);
            Visible=current!=null;
            Invalidate();
        }
        int PlotWidth{get{return Math.Max(1,Width-LeftMargin-14);}}
        protected override void OnMouseMove(MouseEventArgs e){
            base.OnMouseMove(e);
            if(draft==null)return;
            var grid=draft.Grid;
            int index=e.X<LeftMargin||e.X>=LeftMargin+PlotWidth||e.Y<41||e.Y>Height-48?-1:
                (e.X-LeftMargin)*grid.DataRows/PlotWidth;
            if(index==selected)return;
            selected=index;
            detail.RemoveAll();
            if(index>=0){
                var row=grid.Rows[index+1];
                detail.SetToolTip(this,row[0].Label+"\n"+String.Join("\n",Enumerable.Range(1,row.Length-1)
                    .Select(j=>grid.Rows[0][j].Label+"  "+row[j].Label)));
            }
        }
        void Caption(Graphics g,string value,Rectangle bounds,Color color,TextFormatFlags align,Font font){
            TextRenderer.DrawText(g,value,font,bounds,color,align|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|
                TextFormatFlags.NoPrefix|TextFormatFlags.SingleLine|TextFormatFlags.NoPadding);
        }
        static string Tick(double value,FormatKind unit){
            bool percent=unit==FormatKind.Percent;
            if(percent)value*=100;
            double n=Math.Abs(value);
            string format=n>=1e7||(n>0&&n<.001)?"0.##E+0":"0.###";
            return (unit==FormatKind.Yuan?"¥":"")+value.ToString(format,Invariant)+(percent?"%":"");
        }
        protected override void OnPaint(PaintEventArgs e){
            base.OnPaint(e);
            if(draft==null)return;
            Graphics g=e.Graphics;
            g.SmoothingMode=SmoothingMode.AntiAlias;
            var grid=draft.Grid;
            var rows=grid.Rows;
            int count=grid.DataRows,series=rows[0].Length-1,top=52,bottom=Height-65;
            float width=PlotWidth/(float)count;
            double[] values=rows.Skip(1).SelectMany(r=>r.Skip(1)).Select(v=>(double)v.Number.Value).ToArray();
            double min=Math.Min(0,values.Min()),max=Math.Max(0,values.Max());
            if(max==min)max=1;
            double target=(max-min)/4,power=Math.Pow(10,Math.Floor(Math.Log10(target)));
            double step=power*new[]{1,2,2.5,5,10,20}.First(s=>power*s>=target);
            int low=(int)Math.Floor(min/step),high=(int)Math.Ceiling(max/step);
            Func<double,float> y=v=>bottom-(float)((bottom-top)*(v/step-low)/(high-low));
            Caption(g,draft.Title,new Rectangle(16,6,Width-32,34),ink,TextFormatFlags.Left,heading);
            using(var rule=new Pen(Color.FromArgb(224,233,239)))
            using(var axis=new Pen(Color.FromArgb(144,166,178))){
                for(int i=low;i<=high;i++){
                    float at=y(i*step);
                    g.DrawLine(i==0?axis:rule,LeftMargin,at,LeftMargin+PlotWidth,at);
                    Caption(g,Tick(i*step,rows[1][1].Kind),new Rectangle(2,(int)at-12,LeftMargin-10,24),
                        text,TextFormatFlags.Right,small);
                }
            }
            int interval=(int)Math.Ceiling(59/width);
            for(int i=0;i<count;i+=interval){
                int w=(int)(width*interval);
                int x=(int)(LeftMargin+width*(i+.5));
                Caption(g,rows[i+1][0].Label,new Rectangle(Math.Min(x-w/2,Width-w-3),bottom+4,w-2,22),
                    text,TextFormatFlags.HorizontalCenter,small);
            }
            for(int j=0;j<series;j++){
                Color color=ColorTranslator.FromHtml("#"+ChartColors[j]);
                using(var brush=new SolidBrush(color))
                using(var stroke=new Pen(color,2.5f){LineJoin=LineJoin.Round}){
                    var points=Enumerable.Range(0,count).Select(i=>new PointF(LeftMargin+width*(i+.5f),
                        y(values[i*series+j]))).ToArray();
                    if(grid.Chart=="linechart"){
                        g.DrawLines(stroke,points);
                        if(count<=24)foreach(var pt in points)g.FillEllipse(brush,pt.X-3.5f,pt.Y-3.5f,7,7);
                    }else{
                        float bar=Math.Min(55,width*.74f/series),zero=y(0);
                        foreach(var pt in points){
                            float x=pt.X+bar*(j-series*.5f);
                            if(pt.Y!=zero)g.FillRectangle(brush,x,Math.Min(zero,pt.Y),Math.Max(1,bar-1),Math.Abs(zero-pt.Y));
                        }
                    }
                    int space=Math.Min(148,(Width-24)/series),start=(Width-series*space)/2+j*space;
                    g.FillEllipse(brush,start,Height-22,10,10);
                    Caption(g,rows[0][j+1].Label,new Rectangle(start+16,Height-30,space-24,26),ink,TextFormatFlags.Left,small);
                }
            }
        }
    }
}
