use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let base =
        PathBuf::from(env::var("SystemRoot").unwrap()).join("Microsoft.NET/Framework64/v4.0.30319");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=apps");
    for name in ["Office", "Window", "Projects", "Text"] {
        let file = out.join(format!("Servant{name}.exe"));
        let extra: &[&str] = match name {
            "Projects" => &["apps\\Mailbox.cs", "apps\\MailCopy.cs", "apps\\Activity.cs"],
            "Window" => &[
                "apps\\Movie.cs",
                "apps\\Choice.cs",
                "apps\\ChoicePicker.cs",
                "apps\\FormFill.cs",
                "apps\\Plan.cs",
                "apps\\PlanEditor.cs",
                "apps\\Region.cs",
                "apps\\Privacy.cs",
            ],
            "Office" => &[
                "apps\\Tabular.cs",
                "apps\\Sheet.cs",
                "apps\\Chart.cs",
                "apps\\ChartPreview.cs",
                "apps\\Report.cs",
                "apps\\Guide.cs",
                "apps\\GuideForm.cs",
                "apps\\OfficeForm.cs",
                "apps\\Revision.cs",
                "apps\\RevisionForm.cs",
                "apps\\Reading.cs",
                "apps\\ReadWorkbook.cs",
                "apps\\ReadingForm.cs",
            ],
            _ => &[],
        };
        let status=Command::new(base.join("csc.exe"))
            .args(["/nologo","/utf8output","/optimize+","/target:winexe","/platform:x64","/codepage:65001",
                "/r:System.Security.dll,System.Windows.Forms.dll,System.Drawing.dll,System.Web.Extensions.dll,System.IO.Compression.dll,System.Xml.Linq.dll",
                "/r:UIAutomationClient.dll,UIAutomationTypes.dll,WindowsBase.dll"])
            .arg(format!("/lib:{}",base.join("WPF").display()))
            .arg(format!("/out:{}",file.display()))
            .arg("apps\\Common.cs")
            .arg("apps\\Recent.cs")
            .arg("apps\\RecentForm.cs")
            .arg(format!("apps\\{name}.cs"))
            .args(extra)
            .status().expect("Windows .NET Framework compiler");
        assert!(status.success(), "Cannot build {name}");
        let hash = Sha256::digest(fs::read(&file).unwrap());
        println!("cargo:rustc-env={name}_SHA={hash:x}");
    }
}
