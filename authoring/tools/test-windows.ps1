if(!('PetPractice' -as [type])){
Add-Type -TypeDefinition @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class PetPractice {
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr root,int id);
  [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr root);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr h,uint msg,int n,StringBuilder buf);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr h,IntPtr prev,string cls,IntPtr title);
  private delegate bool Visit(IntPtr h, IntPtr ctx);
  [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr root,Visit visit,IntPtr ctx);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern int GetClassNameW(IntPtr h,StringBuilder name,int length);
  [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] private static extern int GetDlgCtrlID(IntPtr h);
  public static IntPtr FileEdit(IntPtr popup,int pid){
    IntPtr found=IntPtr.Zero;
    EnumChildWindows(popup,(h,ctx)=>{
        var name=new StringBuilder(100);
        if(Own(h,pid)&&IsWindowVisible(h)&&GetClassNameW(h,name,100)>0&&name.ToString()=="Edit"){
            if (GetDlgCtrlID(h)==1152||GetDlgCtrlID(h)==1001||GetDlgCtrlID(h)==1148)found=h;
        }
        return true;
    },IntPtr.Zero);
    return found;
  }
  public static bool Own(IntPtr h,int pid) { int owner;return h!=IntPtr.Zero&&GetWindowThreadProcessId(h,out owner)!=0&&owner==pid; }
  public static string Read(IntPtr h,int pid) {
    if (!Own(h,pid)) throw new Exception("Wrong test window");
    var buf=new StringBuilder(2048);SendMessageW(h,13,buf.Capacity,buf);return buf.ToString();
  }
}
"@
}
function Send-PracticeClick([IntPtr]$parent,[int]$id){
    $button=[PetPractice]::GetDlgItem($parent,$id)
    if($app.HasExited -or ![PetPractice]::Own($button,$app.Id) -or ![PetPractice]::PostMessageW($button,245,0,0)){
        throw "Missing local button $id"
    }
}

