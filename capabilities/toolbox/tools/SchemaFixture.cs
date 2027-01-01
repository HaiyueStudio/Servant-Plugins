using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;

// Optional, offline test using the pinned .NET Framework Open XML SDK.
// Run only on locally generated fixture outputs, never documents from the user.
internal static class SchemaFixture {
    static int Main(string[] args){
        var validator=new OpenXmlValidator();
        var failures=new HashSet<string>();
        int spreadsheets=0,documents=0;
        foreach(var file in Directory.GetFiles(args[0],"*.*",SearchOption.AllDirectories)){
            bool workbook=file.EndsWith(".xlsx",StringComparison.OrdinalIgnoreCase);
            if(!workbook&&!file.EndsWith(".docx",StringComparison.OrdinalIgnoreCase))continue;
            if(workbook)spreadsheets++;else documents++;
            using(var package=workbook?(OpenXmlPackage)SpreadsheetDocument.Open(file,false):WordprocessingDocument.Open(file,false)){
                foreach(var issue in validator.Validate(package).Take(20)){
                    failures.Add((issue.Path==null?"unknown part":issue.Path.XPath)+" "+issue.Description);
                }
            }
        }
        foreach(var error in failures.Take(12))Console.Error.WriteLine(error);
        bool guides=args.Length==2&&args[1]=="guides";
        bool mail=args.Length==2&&args[1]=="mail";
        int minimum=guides?0:mail?3:8;
        if(failures.Count!=0||documents<3||spreadsheets<minimum)return 1;
        Console.WriteLine("PASS Open XML SDK schemas ({0} XLSX, {1} DOCX)",spreadsheets,documents);
        return 0;
    }
}
