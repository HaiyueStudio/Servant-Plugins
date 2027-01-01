//! The desktop command parser and the JSONL API share one static allowlist.
//! Identifiers never become executable paths, arguments to a shell or URLs.
use anyhow::{Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Filter,
    Artifact,
    Collection,
    Text,
    Ticket,
    Draft,
    Sections,
}

pub struct Tool {
    pub app: &'static str,
    pub op: &'static str,
    names: &'static [&'static str],
    shape: Shape,
    summary: &'static str,
    effect: &'static str,
}
macro_rules! tool {
    ($app:literal, $op:literal, $names:expr, $shape:ident, $effect:literal, $summary:literal) => {
        Tool {
            app: $app,
            op: $op,
            names: &$names,
            shape: Shape::$shape,
            effect: $effect,
            summary: $summary,
        }
    };
}
pub const TOOLS: &[Tool] = &[
    tool!(
        "Office",
        "recent",
        ["最近成果"],
        Filter,
        "read",
        "查看当前范围最近生成记录，可选全部、文档、表格、截图、录屏或资料包"
    ),
    tool!(
        "Office",
        "bundle",
        ["打包成果"],
        Collection,
        "copy",
        "按顺序读取本范围 2 至 8 个原件编号，最多 64 MiB，复制为本地未加密 ZIP"
    ),
    tool!(
        "Office",
        "locate",
        ["核对成果"],
        Artifact,
        "read",
        "按编号校验文件内容并返回路径，不打开文件"
    ),
    tool!(
        "Office",
        "handoff",
        ["交给桌面"],
        Artifact,
        "grant",
        "为本机成果窗口生成一份文件的两分钟一次性交接码"
    ),
    tool!(
        "Office",
        "revokehandoff",
        ["撤销交接"],
        Artifact,
        "revoke",
        "停止指定成果的交接，不删除文件"
    ),
    tool!(
        "Flow",
        "checklist",
        ["待办表"],
        Draft,
        "create",
        "从 Markdown 提取未完成项，按原顺序去重并生成 Excel"
    ),
    tool!(
        "Text",
        "count",
        ["字数统计", "统计字数"],
        Text,
        "memory",
        "统计字符、汉字和英文词"
    ),
    tool!(
        "Text",
        "unique",
        ["逐行去重", "文本去重"],
        Text,
        "memory",
        "保序去重，忽略空行和行首尾空白"
    ),
    tool!(
        "Text",
        "tasks",
        ["提取待办"],
        Text,
        "memory",
        "提取 Markdown 未勾选项，跳过围栏代码块"
    ),
    tool!(
        "Text",
        "tidy",
        ["整理空格"],
        Text,
        "memory",
        "合并连续空格和空行，不适合代码"
    ),
    tool!(
        "Office",
        "document",
        ["文档", "写文档"],
        Draft,
        "create",
        "从文本与基础 Markdown 生成 Word"
    ),
    tool!(
        "Office",
        "sheet",
        ["表格", "做表格"],
        Draft,
        "create",
        "从 CSV 或 TSV 生成 Excel"
    ),
    tool!(
        "Office",
        "columnchart",
        ["柱状图"],
        Draft,
        "create",
        "从类别与 1–4 列同单位数值生成 Excel 柱状图"
    ),
    tool!(
        "Office",
        "linechart",
        ["折线图"],
        Draft,
        "create",
        "按类别输入顺序生成 Excel 折线图"
    ),
    tool!(
        "Office",
        "budget",
        ["预算", "预算表"],
        Draft,
        "create",
        "按项目、数量、单价生成预算表"
    ),
    tool!(
        "Office",
        "weekly",
        ["周报"],
        Sections,
        "create",
        "按进展、计划、风险生成周报"
    ),
    tool!(
        "Office",
        "minutes",
        ["会议纪要"],
        Sections,
        "create",
        "按决议、行动项、待确认事项生成纪要"
    ),
    tool!(
        "Office",
        "guide",
        ["图文说明"],
        Ticket,
        "create",
        "将同档案同项目核对过的截图与步骤写入 Word 文档"
    ),
    tool!(
        "Office",
        "receivechart",
        ["接收图表"],
        Ticket,
        "create",
        "使用同档案同项目的一次性图表草稿创建 Excel"
    ),
    tool!(
        "Office",
        "revise",
        ["编辑副本"],
        Ticket,
        "copy",
        "按桌面应用授权的变更生成副本"
    ),
    tool!(
        "Office",
        "review",
        ["读取摘要"],
        Ticket,
        "read",
        "读取已核对的正文检索或表格汇总摘要"
    ),
    tool!(
        "Office",
        "extract",
        ["导出筛选"],
        Ticket,
        "create",
        "导出已授权的筛选或分组结果到新表格"
    ),
    tool!(
        "Window",
        "capture",
        ["截图"],
        Ticket,
        "capture",
        "保存选定窗口或指定区域的 PNG，支持固定遮挡"
    ),
    tool!(
        "Window",
        "record",
        ["录屏"],
        Ticket,
        "capture",
        "录制选定窗口或指定区域的 AVI，支持逐帧固定遮挡"
    ),
    tool!(
        "Window",
        "frame",
        ["录屏取帧"],
        Ticket,
        "create",
        "从已在窗口助手核对的录屏中另存指定一帧为 PNG"
    ),
    tool!(
        "Window",
        "inspect",
        ["查看控件"],
        Ticket,
        "read",
        "读取授权窗口内的可用控件名称"
    ),
    tool!(
        "Window",
        "invoke",
        ["点击"],
        Ticket,
        "interact",
        "调用指定按钮"
    ),
    tool!(
        "Window",
        "fill",
        ["填写"],
        Ticket,
        "interact",
        "写入一个获准的输入框"
    ),
    tool!(
        "Window",
        "form",
        ["填表"],
        Ticket,
        "interact",
        "写入一组获准的输入框"
    ),
    tool!(
        "Window",
        "check",
        ["设置勾选"],
        Ticket,
        "interact",
        "核对并设置一项复选框状态，不重复切换"
    ),
    tool!(
        "Window",
        "select",
        ["下拉选择"],
        Ticket,
        "interact",
        "按确切名称选择已授权的单选下拉项并核对"
    ),
    tool!(
        "Window",
        "plan",
        ["组合填表"],
        Ticket,
        "interact",
        "按已核对的步骤填写文本、勾选和选择下拉项，遇变化停止，不点击提交"
    ),
];

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Input {
    Filter {
        format: String,
        #[serde(default = "first_page")]
        page: u8,
    },
    Artifact {
        id: String,
    },
    Collection {
        ids: Vec<String>,
    },
    Text {
        text: String,
    },
    Ticket {
        ticket: String,
    },
    Draft {
        title: String,
        body: String,
    },
    Sections {
        title: String,
        sections: [String; 3],
    },
}
fn first_page() -> u8 {
    1
}
fn title_ok(s: &str) -> bool {
    !s.trim().is_empty()
        && s.encode_utf16().count() <= 128
        && !s.contains(['|', '｜'])
        && !s.chars().any(char::is_control)
}
impl Tool {
    pub fn id(&self) -> String {
        format!("{}.{}", self.app.to_ascii_lowercase(), self.op)
    }
    pub fn cancel_mode(&self) -> &'static str {
        match self.op {
            "record" => "stop_and_save",
            "inspect" | "review" | "recent" | "locate" => "abort",
            _ if self.shape == Shape::Text => "abort",
            _ => "none",
        }
    }
    pub fn timeout_ms(&self) -> u64 {
        match self.op {
            "record" => 35000,
            // UI Automation crosses process boundaries. Six changes can
            // require over 80 individual control inspections on a valid plan.
            "plan" => 16000,
            "bundle" => 20000,
            "checklist" => 14000,
            _ => 7000,
        }
    }
    fn limit(&self) -> usize {
        match self.shape {
            _ if self.app == "Flow" => 16000,
            Shape::Filter => 8,
            Shape::Artifact => 11,
            Shape::Collection => 128,
            Shape::Text => 16000,
            Shape::Ticket => 32,
            _ => 48000,
        }
    }
    pub fn describe(&self) -> Value {
        let string = json!({"type":"string","minLength":1});
        let title = json!({"type":"string","minLength":1,"maxLength":128,"pattern":"^[^|｜\\u0000-\\u001F]+$"});
        let props = match self.shape {
            Shape::Filter => {
                json!({"format":{"type":"string","enum":["all","docx","xlsx","png","avi","zip"]},"page":{"type":"integer","minimum":1,"maximum":8,"default":1}})
            }
            Shape::Artifact => json!({"id":{"type":"string","pattern":"^[zZ]?[0-9a-fA-F]{10}$"}}),
            Shape::Collection => {
                json!({"ids":{"type":"array","minItems":2,"maxItems":8,"uniqueItems":true,
                "items":{"type":"string","pattern":"^[0-9a-fA-F]{10}$"}}})
            }
            Shape::Text => json!({"text":string}),
            Shape::Ticket => json!({"ticket":{"type":"string","pattern":"^[0-9a-fA-F]{32}$"}}),
            Shape::Draft => json!({"title":title,"body":string}),
            Shape::Sections => {
                json!({"title":title,"sections":{"type":"array","minItems":3,"maxItems":3,
                "items":{"type":"string","minLength":1,"pattern":"^[^|｜]+$"}}})
            }
        };
        let required = props
            .as_object()
            .unwrap()
            .keys()
            .filter(|k| k.as_str() != "page")
            .collect::<Vec<_>>();
        json!({"id":self.id(),"command":self.names[0],"description":self.summary,
            "effect":self.effect,"oneUseTicket":self.shape==Shape::Ticket,"maxArgumentBytes":self.limit(),
            "timeoutMs":self.timeout_ms(),"cancel":self.cancel_mode(),
            "inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}})
    }
    pub fn argument(&self, input: Input) -> Result<String> {
        let arg = match (self.shape, input) {
            (Shape::Filter, Input::Filter { format, page }) => {
                ensure!((1..=8).contains(&page), "页码须为 1 至 8");
                ensure!(
                    matches!(
                        format.as_str(),
                        "all" | "docx" | "xlsx" | "png" | "avi" | "zip"
                    ),
                    "未知文件类型"
                );
                format!("{format} {page}")
            }
            (Shape::Artifact, Input::Artifact { id }) => {
                check_artifact(&id)?;
                id
            }
            (Shape::Collection, Input::Collection { ids }) => {
                check_inputs(ids.iter().map(String::as_str))?;
                ids.join(",")
            }
            (Shape::Text, Input::Text { text }) => text,
            (Shape::Ticket, Input::Ticket { ticket }) => {
                ensure!(
                    ticket.len() == 32 && ticket.bytes().all(|b| b.is_ascii_hexdigit()),
                    "授权格式错误"
                );
                ticket
            }
            (Shape::Draft, Input::Draft { title, body }) => {
                ensure!(
                    title_ok(&title) && !body.trim().is_empty(),
                    "需要有效标题和正文"
                );
                format!("{title}|{body}")
            }
            (Shape::Sections, Input::Sections { title, sections }) => {
                ensure!(
                    title_ok(&title)
                        && sections
                            .iter()
                            .all(|s| !s.trim().is_empty() && !s.contains(['|', '｜'])),
                    "标题或分段无效"
                );
                format!("{title}|{}", sections.join("|"))
            }
            _ => bail!("输入与工具不匹配"),
        };
        ensure!(
            !arg.trim().is_empty() && arg.len() <= self.limit() && !arg.contains('\0'),
            "输入为空、过长或含有空字符"
        );
        Ok(arg)
    }
}
pub fn by_id(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id() == id)
}
pub fn inventory() -> Value {
    json!({"v":1,"tools":TOOLS.iter().map(Tool::describe).collect::<Vec<_>>()})
}
fn check_inputs<'a>(ids: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        ensure!(
            id.len() == 10 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "只能加入十位原件编号，用逗号分开"
        );
        ensure!(
            seen.insert(id.to_ascii_lowercase()),
            "请勿重复加入同一份成果"
        );
    }
    ensure!((2..=8).contains(&seen.len()), "请选择 2 至 8 份成果");
    Ok(())
}

fn check_artifact(id: &str) -> Result<()> {
    let id = id.strip_prefix(['z', 'Z']).unwrap_or(id);
    ensure!(
        id.len() == 10 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "请输入十位成果编号或带 z 前缀的资料包编号"
    );
    Ok(())
}
pub fn parse(text: &str) -> Result<(&'static Tool, &str)> {
    let (name, args) = text
        .trim_start()
        .split_once(char::is_whitespace)
        .unwrap_or((text.trim(), ""));
    let Some(tool) = TOOLS.iter().find(|t| t.names.contains(&name)) else {
        bail!("未注册的工具")
    };
    let arg = match tool.shape {
        Shape::Filter => match args.trim() {
            "" | "全部" | "all" => "all",
            "文档" | "docx" => "docx",
            "表格" | "xlsx" => "xlsx",
            "截图" | "png" => "png",
            "录屏" | "avi" => "avi",
            "资料包" | "zip" => "zip",
            raw if raw.split_once(' ').is_some_and(|(kind, page)| {
                matches!(
                    kind,
                    "全部"
                        | "文档"
                        | "表格"
                        | "截图"
                        | "录屏"
                        | "all"
                        | "docx"
                        | "xlsx"
                        | "png"
                        | "avi"
                        | "资料包"
                        | "zip"
                ) && matches!(page.as_bytes(), [b'1'..=b'8'])
            }) =>
            {
                raw
            }
            _ => bail!("请选择全部、文档、表格、截图、录屏或资料包，可在分类后加页码 1 至 8"),
        },
        Shape::Artifact => {
            check_artifact(args.trim())?;
            args.trim()
        }
        Shape::Collection => {
            let raw = args.trim();
            ensure!(raw.len() <= tool.limit(), "编号列表过长");
            check_inputs(raw.split([',', '，']).map(str::trim))?;
            raw
        }
        Shape::Text => args,
        _ if matches!(tool.op, "sheet" | "budget" | "columnchart" | "linechart") => {
            args.trim_matches([' ', '\r', '\n'])
        }
        _ => args.trim(),
    };
    if tool.shape == Shape::Ticket {
        ensure!(
            arg.len() == 32 && arg.bytes().all(|b| b.is_ascii_hexdigit()),
            "请从桌面工具复制授权指令。"
        );
    }
    ensure!(
        !arg.trim().is_empty() && arg.len() <= tool.limit() && !arg.contains('\0'),
        "参数为空或超过限制"
    );
    Ok((tool, arg))
}

#[test]
fn registration_is_unambiguous() {
    let mut ids = std::collections::HashSet::new();
    let mut labels = std::collections::HashSet::new();
    for tool in TOOLS {
        assert!(ids.insert(tool.id()));
        for name in tool.names {
            assert!(labels.insert(name));
        }
        assert_eq!(by_id(&tool.id()).unwrap().op, tool.op);
        assert_eq!(
            tool.describe()["inputSchema"]["additionalProperties"],
            false
        );
    }
    assert!(
        by_id("text.count")
            .unwrap()
            .argument(Input::Text {
                text: "文".repeat(5400)
            })
            .is_err()
    );
}

#[test]
fn recent_and_handoff_reject_paths_and_ambiguous_input() {
    assert_eq!(parse("最近成果").unwrap().1, "all");
    assert_eq!(parse("最近成果 全部 2").unwrap().1, "全部 2");
    assert!(parse("最近成果 文档 9").is_err());
    assert_eq!(parse("最近成果 截图").unwrap().1, "png");
    assert_eq!(parse("交给桌面 123456789A").unwrap().1, "123456789A");
    for command in [
        "最近成果 C:/",
        "交给桌面",
        "交给桌面 ../abc1234",
        "核对成果 0000000000 /open",
        "核对成果 123456789g",
    ] {
        assert!(parse(command).is_err());
    }
    assert!(
        by_id("office.recent")
            .unwrap()
            .argument(Input::Filter {
                format: "exe".into(),
                page: 1
            })
            .is_err()
    );
    assert!(
        by_id("office.locate")
            .unwrap()
            .argument(Input::Artifact {
                id: "/windows/x".into()
            })
            .is_err()
    );
    assert!(
        by_id("office.handoff")
            .unwrap()
            .argument(Input::Ticket {
                ticket: "a".repeat(32)
            })
            .is_err()
    );
}

#[test]
fn zip_inputs_are_distinct_originals_only() {
    let op = by_id("office.bundle").unwrap();
    let raw = "aA00000001,0000000002";
    assert_eq!(
        op.argument(Input::Collection {
            ids: vec!["aA00000001".into(), "0000000002".into()]
        })
        .unwrap(),
        raw
    );
    assert_eq!(
        parse("打包成果 aA00000001， 0000000002").unwrap().0.id(),
        op.id()
    );
    for bad in [
        "aa00000001",
        "aa00000001,AA00000001",
        "aa00000001,../bad.docx",
        "aa00000001,z0000000002",
        "aa00000001,,0000000002",
    ] {
        assert!(parse(&format!("打包成果 {bad}")).is_err());
    }
    assert!(
        op.argument(Input::Collection {
            ids: (0..9).map(|i| format!("{i:010}")).collect()
        })
        .is_err()
    );
    assert!(
        op.argument(Input::Collection {
            ids: vec![raw.into(), "0000000003".into()]
        })
        .is_err()
    );
    assert_eq!(parse("最近成果 资料包").unwrap().1, "zip");
    assert_eq!(parse("核对成果 ZaA00000001").unwrap().1, "ZaA00000001");
    assert!(parse("交给桌面 y0000000002").is_err());
}
