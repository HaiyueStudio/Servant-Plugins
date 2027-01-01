//! Only closed arithmetic expressions can cross from the model into a planner.
//! No JavaScript, files, chat history, persistent memory or shell commands.
use crate::{
    arcade::{BLOCKS, CRATE, GEMS, Game, Job, MERGE, SUDOKU, Trial},
    conversation::{Request, Session, Update},
};
use anyhow::{Context, Result, bail, ensure};
use std::time::{Duration, Instant};
const SLIDE: &str = include_str!("../brain/contracts/2048.json");
const PUSH: &str = include_str!("../brain/contracts/sokoban-3d.json");

fn contract(game: Game) -> Option<&'static str> {
    match game {
        crate::arcade::MINE | crate::arcade::GLOBE => {
            Some(include_str!("../brain/mine-contract.json"))
        }
        SUDOKU => Some(include_str!("../brain/contracts/sudoku.json")),
        GEMS => Some(include_str!("../brain/contracts/match-3.json")),
        BLOCKS => Some(include_str!("../brain/contracts/tetris.json")),
        _ => None,
    }
}
#[derive(serde::Deserialize)]
struct Vocabulary<'a> {
    #[serde(borrow)]
    features: [&'a str; 8],
    #[serde(borrow)]
    failures: [&'a str; 4],
    #[serde(borrow)]
    search: [&'a str; 3],
}
fn vocab(game: Game) -> Option<Vocabulary<'static>> {
    Some(serde_json::from_str(contract(game)?).expect("embedded game contract"))
}
pub fn valid(code: &str) -> bool {
    if crate::mine::valid(code) {
        return true;
    }
    let code = if let Some((expr, schedule)) = code.split_once('Z') {
        if !matches!(schedule.as_bytes(), [b'1'..=b'6', b'2'..=b'9', b'0'..=b'3']) {
            return false;
        }
        expr
    } else {
        code
    };
    let adaptive = matches!(code.as_bytes(), [b'P', b'2', b'G' | b'L' | b'B', ..]);
    if !(4..=51).contains(&code.len())
        || !(adaptive || code.starts_with("P1G") || code.starts_with("P1L"))
    {
        return false;
    }
    let mut depth = 0;
    let mut feature = false;
    for op in code.bytes().skip(3) {
        match op {
            b'a'..=b'h' => {
                depth += 1;
                feature = true;
            }
            b'0'..=b'9' => depth += 1,
            b'Q' if adaptive && depth > 0 => {}
            b'R' | b'T' if adaptive && depth >= 2 => depth -= 1,
            b'A' | b'S' | b'M' | b'X' | b'N' if depth >= 2 => depth -= 1,
            _ => return false,
        }
    }
    depth == 1 && feature
}
fn features(game: Game) -> [&'static str; 8] {
    if let Some(v) = vocab(game) {
        return v.features;
    }
    if game == MERGE {
        [
            "本步得分的对数",
            "空格数",
            "同值相邻对数",
            "相邻非空等级差之和的负数",
            "最高等级",
            "角落最高等级",
            "逆序惩罚（非正）",
            "蛇形排列加权值",
        ]
    } else {
        [
            "常数零",
            "到位数",
            "各箱到最近目标距离和的负数",
            "各目标到最近箱距离和的负数",
            "未到位箱临墙数的负数",
            "人到最近未到位箱距离的负数",
            "步数负值",
            "本步推动箱子为1否则0",
        ]
    }
}
pub fn describe(game: Game, code: &str) -> String {
    if crate::mine::valid(code) {
        return format!("\n- 独立 WASM · {} · {code}", method(game, code));
    }
    if !valid(code) {
        return String::new();
    }
    let (code, schedule) = code.split_once('Z').unwrap_or((code, ""));
    let names = features(game);
    let mut stack = Vec::new();
    for op in code.bytes().skip(3) {
        match op {
            b'a'..=b'h' => stack.push(names[(op - b'a') as usize].to_owned()),
            b'0'..=b'9' => stack.push((op as char).to_string()),
            b'Q' => {
                let a = stack.pop().unwrap();
                stack.push(format!("({a})²"));
            }
            _ => {
                let b = stack.pop().unwrap();
                let a = stack.pop().unwrap();
                let operator = match op {
                    b'A' => "+",
                    b'S' => "−",
                    b'M' => "×",
                    b'X' => "max",
                    b'T' => ">",
                    b'R' => "÷",
                    _ => "min",
                };
                stack.push(if op == b'R' {
                    format!("({a} ÷ (1+|{b}|))")
                } else if matches!(op, b'X' | b'N') {
                    format!("{operator}({a}, {b})")
                } else {
                    format!("({a} {operator} {b})")
                });
            }
        }
    }
    let mode = method(game, code);
    let detail = if schedule.is_empty() {
        String::new()
    } else {
        format!(
            "，宽度 {}，后续权重 0.{}，分支规则 {}",
            &schedule[0..1],
            &schedule[1..2],
            &schedule[2..]
        )
    };
    format!("\n- 独立 WASM · {mode}{detail}\n- 评分为 {}", stack[0])
}
fn method(game: Game, code: &str) -> &'static str {
    if game.mine() {
        return if code.len() > 7 && code.as_bytes().last().is_some_and(|v| *v >= b'5') {
            "双层分支反证"
        } else if code.contains('C') {
            "条件反证搜索"
        } else if code.len() > 7 {
            "假设传播"
        } else {
            "直接推理"
        };
    }
    if let Some(v) = vocab(game) {
        return v.search[match code.as_bytes()[2] {
            b'G' => 0,
            b'L' => 1,
            _ => 2,
        }];
    }
    match (game == MERGE, code.as_bytes()[2] == b'L') {
        (true, false) => "逐步评分",
        (true, true) => "模拟下一步",
        (false, false) => "兼顾步数的路径搜索",
        (false, true) => "优先接近目标的搜索",
    }
}
fn prompt(game: Game) -> Result<String> {
    if !game.plans() {
        return Ok(format!(
            "为{}设计四个不同的战术搜索程序，只输出 JSON 字符串数组。公开条件按编号 0 到 3 为 {:?}。动作依次为 {:?}。程序格式 0xyabcdKijklw。x、y 各为 1 到 3 的条件编号。条件 0 成立时按条件 x 在动作编号 a、b 中选，否则按 y 在 c、d 中选。动作编号 0 到 3，ab 与 cd 必须不同。K 之后 i,j,k,l 是四个动作各自的理想局面，单个 0 到 7 数字，低位到高位分别表示条件 1、2、3。按不同位数量选择最近的局面，跨战术的附加代价 w 为 1 到 3。平局由条件树决定。例 0120123K17532。",
            game.name, game.predicates, game.actions
        ));
    }
    if game.mine() {
        return Ok(format!(
            "为{}生成四个不同搜索算法，仅返回 JSON 字符串数组。每个程序以 W1D 开头，D 扫描确定解，之后 0 至 4 个搜索操作，H 假设有雷、S 假设安全，矛盾则反选，C 表示只对至少 2+第四位%3 个线索覆盖的格子执行下一假设。末尾四个十进制数字依次控制传播深度减二、风险聚合（模5为均值、最小、最大、均值与最小的平均、两端平均，>=5 惩罚多线索否则鼓励）、线索权重、条件阈值（末位>=5 时在第一层假设下再选择一个多约束未知格，对其两种状态分别传播，两支都矛盾则反选）。例 W1DCHS3120。{}",
            game.name,
            contract(game).unwrap()
        ));
    }
    if let Some(data) = contract(game) {
        return Ok(format!(
            "根据规则和接口示例生成四种候选策略，仅输出 JSON 字符串数组。每个程序用 P2G、P2L、P2B 开头，依次对应 search 列表三种搜索方式，至少选两种。其后为1到48个指令，用后缀栈计算，分高者优先。a 到 h 依次读取 features 八项，0到9为单个常量。Q 将栈顶平方。A S M X N R T 分别把最后两个值 x,y 替换为 x+y、x-y、x*y、最大值、最小值、x/(1+abs(y))、x大于y时1否则0。不得下溢，最后恰好一个结果，至少用到一个特征。示例 P2Lab2MA 表示 a+2*b。尝试构造非线性特征。游戏数据如下\n{data}"
        ));
    }
    let contract = match game {
        MERGE => SLIDE,
        CRATE => PUSH,
        _ => bail!("该游戏暂无规则接口"),
    };
    let names = features(game)
        .iter()
        .zip('a'..='h')
        .map(|(n, k)| format!("{k}={n}"))
        .collect::<Vec<_>>()
        .join("，");
    Ok(format!(
        "请根据以下完整规则和公开接口样例，设计四个不同的游戏评分算法。仅输出 JSON 字符串数组，无注释、无代码块。\n{contract}\n每个程序由 P1G 或 P1L 开头，之后是 1–48 个 ASCII 字符的后缀表达式，用栈计算，分数越高越优。G 对随机游戏逐步决策，对确定游戏按评分减步数搜索。L 对随机游戏采样下一步并累加其评分的 0.65 倍，对确定游戏降低步数惩罚以优先探索。输入为候选动作后的特征。{names}。小写 a 到 h 和单个数字 0 到 9 为入栈操作。大写 A S M X N 分别将栈顶两个数替换为加、减、乘、最大、最小结果。栈不能下溢，末尾必须恰好一个值，且用到特征。比如 P1Gab2MA 表示 a+2*b。不要输出其他字符。"
    ))
}
pub(crate) fn parse(answer: &str, previous: &str) -> Result<Vec<String>> {
    ensure!(answer.len() <= 2048, "模型返回过长，未启用。");
    let text = answer.trim();
    let text = text
        .strip_prefix("```json")
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(text);
    let mut codes: Vec<String> =
        serde_json::from_str(text).context("模型没有返回评分程序数组，未启用。")?;
    ensure!(
        (2..=8).contains(&codes.len())
            && codes.iter().all(|s| valid(s) || crate::arcade::program(s)),
        "评分程序超出允许的指令范围，未启用。"
    );
    codes.sort();
    codes.dedup();
    codes.retain(|s| s != previous);
    ensure!(codes.len() >= 2, "有效新程序不足两个，未启用。");
    Ok(codes)
}
pub struct Designer {
    pub job: Job,
    session: Session,
    start: Instant,
}
impl Designer {
    pub fn start(job: Job) -> Result<Self> {
        let mut input = prompt(job.game)?;
        if job.game.plans() && !job.game.mine() {
            input.push_str(" 还可在评分程序末尾追加 Zxyz，控制搜索宽度 x 为 1 到 6、后续权重 y 为 2 到 9 除以 10，分支 z 为 0 固定宽度、1 小分支全展开、2 保留首项、3 宽分支截成两项。");
        }
        let session = Session::new("的游戏策略设计助手。按给定语法返回 JSON 数组。".into())?;
        session.send(Request {
            input,
            memory: None,
        })?;
        Ok(Self {
            job,
            session,
            start: Instant::now(),
        })
    }
    pub fn poll(&self) -> Result<Option<Vec<String>>> {
        ensure!(
            self.start.elapsed() < Duration::from_secs(115),
            "算法设计超时，保留原策略。"
        );
        loop {
            match self.session.updates.try_recv() {
                Ok(Update::Answer(text)) => return parse(&text, &self.job.previous).map(Some),
                Ok(Update::Error(e)) => bail!("{e}"),
                Ok(Update::Cancelled) => bail!("已取消"),
                Ok(_) => continue,
                Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(None),
                Err(_) => bail!("模型连接结束，未更改算法。"),
            }
        }
    }
}
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Generation {
    cause: usize,
    amount: u32,
    code: String,
    score: u32,
}
// Six independent outcomes per program. Each records utility, the primary
// objective and completion (for Tetris, survival to the piece limit).
type Suite = [[u32; 3]; 6];
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evolution {
    #[serde(default)]
    cohort: Option<[[u32; 8]; 3]>,
    #[serde(default)]
    pub(crate) transfer: Option<String>,
    history: [Generation; 3],
    pub seeds: Vec<String>,
    old: Suite,
    new: Suite,
    repeat: Suite,
}
fn objective(rows: &Suite) -> u64 {
    rows.iter().map(|r| u64::from(r[1])).sum()
}
fn victories(bits: &[u32; 8]) -> u32 {
    bits.iter().map(|n| n.count_ones()).sum()
}
impl Evolution {
    pub fn preserved(&self) -> bool {
        self.new == self.repeat
            && self
                .cohort
                .as_ref()
                .is_none_or(|[a, b, c]| b == c && victories(b) >= victories(a))
            && self.old.iter().zip(&self.new).all(|(a, b)| b[2] >= a[2])
            && objective(&self.new) >= objective(&self.old)
    }
    pub fn summary(&self, g: Game, t: &Trial) -> Result<String> {
        let v = vocab(g).context("未知训练协议")?;
        let seeds = self.seeds.len();
        ensure!(seeds == 0 || (2..=8).contains(&seeds));
        ensure!(self.seeds.iter().all(|c| g.accepts(c) && *c != t.previous));
        ensure!(t.candidates as usize == if seeds == 0 { 12 } else { seeds + 8 });
        if seeds > 0 {
            ensure!(self.seeds.contains(&self.history[0].code))
        }
        ensure!(
            self.cohort.is_some() == (g == crate::arcade::GLOBE),
            "球面通关复核缺失或不适用"
        );
        let mut lines = vec![];
        if let Some([old, new, replay]) = &self.cohort {
            lines.push(format!(
                "额外 256 局通关复核 · {} → {} 局",
                victories(old),
                victories(new)
            ));
            if new != replay {
                lines.push("通关结果重放不一致。".into())
            } else if victories(new) < victories(old) {
                lines.push("大样本通关数下降，未安装。".into())
            }
        }
        if let Some(code) = &self.transfer {
            ensure!(g.mine() && g.accepts(code) && seeds == 0);
            let source = if g == crate::arcade::MINE {
                "球面扫雷"
            } else {
                "扫雷"
            };
            lines.push(format!(
                "从{source}迁移搜索程序 {code}，在{}重新评测。",
                g.name
            ));
        }
        for (i, r) in self.history.iter().enumerate() {
            ensure!(
                r.cause < 4 && r.amount <= 1_000_000 && g.accepts(&r.code) && r.score <= t.score
            );
            let issue = if r.amount == 0 {
                "无明显失误，继续探索"
            } else {
                v.failures[r.cause]
            };
            lines.push(format!(
                "- 第 {} 轮 · {}（权重 {}） → {}，训练 {} 分",
                i + 1,
                issue,
                r.amount,
                method(g, &r.code),
                r.score
            ));
        }
        ensure!(
            self.history
                .iter()
                .any(|r| r.code == t.code && r.score == t.score)
        );
        for (suite, expected) in [
            (&self.old, t.before),
            (&self.new, t.after),
            (&self.repeat, t.replay),
        ] {
            ensure!(
                suite
                    .iter()
                    .all(|r| r[0] < 1_000_000 && r[1] < 1_000_000 && r[2] <= 1)
            );
            ensure!(suite.iter().map(|r| r[0]).sum::<u32>() == expected);
            if g.mine() {
                let (size, safe) = if g == crate::arcade::MINE {
                    (81, 71)
                } else {
                    (162, 120)
                };
                ensure!(suite.iter().all(|r| r[1] <= safe
                    && r[2] == u32::from(r[1] == safe)
                    && r[0] == r[1] + size * r[2]));
            }
        }
        let metric = match g {
            SUDOKU => "解出题数",
            GEMS => "总分",
            _ if g.mine() => "翻开安全格",
            _ => "消行数",
        };
        lines.push(format!(
            "\n6 局独立验收 · {metric} {} → {}",
            objective(&self.old),
            objective(&self.new)
        ));
        if g.mine() {
            let wins = |s: &Suite| s.iter().map(|r| r[2]).sum::<u32>();
            lines.push(format!(
                "通关 {} / 6 → {} / 6",
                wins(&self.old),
                wins(&self.new)
            ));
        }
        if self.new != self.repeat {
            lines.push("逐局复测结果不一致。".into())
        } else if !self.preserved() {
            lines.push("失去了原本能完成的局面或主要指标下降。".into())
        } else if t.score < t.initial || t.after <= t.before {
            lines.push("训练或独立验收未达到提升条件。".into())
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires explicit consent for one metered 2048 design request"]
    fn live_design() -> Result<()> {
        ensure!(std::env::var("PET_TEST_ONE_2048_REQUEST").as_deref() == Ok("yes"));
        let designer = Designer::start(Job {
            donor: None,
            game: MERGE,
            previous: String::new(),
            round: 1,
        })?;
        loop {
            if let Some(codes) = designer.poll()? {
                println!("PROPOSALS {}", serde_json::to_string(&codes)?);
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    #[test]
    fn reject_outcome_drift() {
        let mut e = Evolution {
            transfer: None,
            cohort: None,
            history: std::array::from_fn(|_| Generation {
                cause: 0,
                amount: 2,
                code: "P2Ga".into(),
                score: 1,
            }),
            seeds: vec![],
            old: [[20, 4, 1]; 6],
            new: [[25, 5, 1]; 6],
            repeat: [[25, 5, 1]; 6],
        };
        assert!(e.preserved());
        e.cohort = Some([[1; 8], [0; 8], [0; 8]]);
        assert!(!e.preserved());
        e.cohort = Some([[1; 8], [2; 8], [4; 8]]);
        assert!(!e.preserved());
        e.cohort = None;
        e.repeat[0][0] += 1;
        e.repeat[1][0] -= 1;
        assert!(!e.preserved());
        e.new[0][2] = 0;
        e.repeat = e.new;
        assert!(!e.preserved());
        e.new = [[30, 3, 1]; 6];
        e.repeat = e.new;
        assert!(!e.preserved());
    }
    #[test]
    fn adaptive_language() {
        for g in [SUDOKU, GEMS, BLOCKS] {
            assert!(!g.accepts("P1Ga"));
            assert!(g.accepts("P2BaQbRc1TA"));
            assert!(prompt(g).unwrap().contains(g.id));
            assert!(describe(g, "P2BaQbRc1TA").contains('²'));
        }
        for s in ["P2Qa", "P2BQ", "P2GaT", "P1GaQ", "P2Laa", "P2GaR", "P2GaD"] {
            assert!(!valid(s))
        }
        assert!(!MERGE.accepts("P2Ga"));
    }
    #[test]
    fn restricted_language() {
        for s in [
            "",
            "P1GaA",
            "P1G0",
            "P1Laab",
            "P1GT",
            "P1Ge;alert()",
            "P1La&x",
            "P1G中文",
        ] {
            assert!(!valid(s));
        }
        assert!(valid("P1GcdA7MbA"));
        assert!(!valid("P1LacSbXN"));
        assert!(parse(r#"["P1Ga","P1Ga"]"#, "").is_err());
        assert!(parse(r#"["P1Ga","P1LbcM"]"#, "").is_ok());
        assert!(parse(r#"["P1Ga","P1Lb;"]"#, "").is_err());
        assert!(describe(MERGE, "P1GcdA7MbA").contains("空格数"));
        assert!(describe(CRATE, "P1GabS").contains("(常数零 − 到位数)"));
        assert!(prompt(CRATE).unwrap().contains("goals"));
    }
}
