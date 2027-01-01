pub mod compiler;
pub mod runtime;
use crate::arcade::*;
use anyhow::{Result, ensure};

pub fn id(code: &str) -> bool {
    code.len() == 65
        && code.starts_with('R')
        && code[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

pub fn prompt(g: Game) -> String {
    let spec=match g{
        MERGE=>"6×6 的 2048。相同数字沿移动方向成对合并每块最多一次，合并值计分，随机空位生成2(90%)或4。输入[宽,高,行优先格子(0空)...,左合法,上合法,右合法,下合法]。返回一个合法方向编号0左1上2右3下。每局136步，最大化总合并分+3倍最大块。诊断为提前终止步数、最大块总和、合并总分、保留。".into(),
        CRATE=>"推箱子，输入[宽,高,人位置,行优先格子(-1墙 0地 1箱)...,目标位置...]，位置为行*宽+列。一次可推一个箱子，不能拉。返回完整方向序列(0左1上2右3下)将所有箱子推至目标。解关10000减步数，不能丢掉旧解。诊断为未解关数和总步数。".into(),
        SUDOKU=>"9×9数独，输入行优先81个数(0空)，一次返回所有空位的填法，每步编码(行*9+列)*10+数字。每行、列和宫必须分别包含1..9各一次。仅比较完整解题数。".into(),
        GEMS=>"8×8三消，相邻交换，同色横竖至少三个消除，下落随机补充，连锁倍率递增。输入[合法交换数N,64组行优先(颜色无色为-1,类型0普通1炸弹2彩虹3超级炸弹),N组(行,列,目标行,目标列,消除数,产生特殊数,是否特殊交换)]。返回一个交换索引。最大化24步得分。诊断为单连次数、无特殊、未触发特殊、低分。".into(),
        BLOCKS=>"10×20俄罗斯方块，输入[可落点数N,当前块,下一块, N组(清行数,分数,是否输,落点高度坐标,落下清行后行优先200格0空1占)]，块号按 IJLOSTZ。返回一个落点索引。70步内最大化生存、消行、得分，降低高度和洞。诊断为早死、有洞、高堆、粗糙。".into(),
        MINE|GLOBE=>"图扫雷，首步由宿主处理。输入[节点数N,总雷数,N个格子(-1未知 -2旗 其他为邻雷数),依次N个邻接表(度数,相邻格索引...)]。返回一个动作，翻开未知i用i，标旗用N+i。踩雷或标错即败，最大化通关数与安全翻开数。诊断为早期踩雷、后期踩雷、误标、停滞的未开格损失。".into(),
        _=>format!("{}的战术选择接口。每次输入四个0或1，依次表示{:?}。返回一个下标选择动作{:?}。由游戏执行具体动作，最大化对局成绩。",g.name,g.predicates,g.actions),
    };
    format!(
        "为{}实现完整独立 Rust 2021 算法。只返回单文件源码，入口 pub fn play(s:&[i32])->Vec<i32>。不要 main、外部依赖、unsafe、extern、mod、属性、文件或环境访问、宏定义。可用标准库、vec!、辅助函数、自定义结构和任意确定性搜索与剪枝。每次调用无持久状态，内存16MiB，约1200万条wasmi燃料，返回1至512个整数，所有下标从0开始，布尔用0和1。控制在12000字符内。{spec} 必须在训练不下降、独立测试严格超过当前算法且复测一致才安装。",
        g.name
    )
}

#[derive(serde::Deserialize, Debug)]
pub struct Report {
    game: String,
    previous: String,
    round: u32,
    code: String,
    train: [Vec<i64>; 2],
    test: [Vec<i64>; 3],
    safe: Option<bool>,
    audit: Option<[u32; 3]>,
    reason: Option<String>,
    faults: Option<[i64; 4]>,
}
pub struct Verdict {
    pub before: i64,
    pub after: i64,
    pub passed: bool,
    pub detail: String,
}
impl Report {
    pub fn assess(&self, job: &Job, code: &str) -> Result<Verdict> {
        let g = job.game;
        ensure!(
            self.game == g.id
                && self.round == job.round
                && self.previous == job.previous
                && self.code == code
                && id(code)
                && code != job.previous,
            "Rust 验收对象无效"
        );
        let (train, test) = match g {
            PATH => (1, 1),
            GLOBE => (32, 262),
            _ => (10, 10),
        };
        ensure!(
            self.train.iter().all(|r| r.len() == train)
                && self.test.iter().all(|r| r.len() == test)
                && self
                    .train
                    .iter()
                    .chain(&self.test)
                    .flatten()
                    .all(|&s| (0..=10_000_000).contains(&s)),
            "Rust 验收样本不完整"
        );
        let sum = |s: &Vec<i64>| s.iter().sum::<i64>();
        let initial = sum(&self.train[0]);
        let score = sum(&self.train[1]);
        let before = sum(&self.test[0]);
        let after = sum(&self.test[1]);
        let losses = self.train[0]
            .iter()
            .zip(&self.train[1])
            .filter(|(x, y)| y < x)
            .count();
        let audited = if g == GLOBE {
            self.audit
                .is_some_and(|[a, b, c]| b == c && b <= 256 && b > a)
        } else {
            true
        };
        let reason = if self.test[1] != self.test[2] {
            "逐局重放不一致"
        } else if score < initial {
            "训练退步"
        } else if after <= before {
            "独立测试未超越"
        } else if !audited || (g.plans() || g == PATH) && self.safe != Some(true) {
            "关键指标或二次验证未通过"
        } else {
            "通过"
        };
        let diagnostic = self
            .faults
            .map_or(String::new(), |f| format!("，训练诊断 {f:?}"));
        let issue = self
            .reason
            .as_deref()
            .filter(|s| !s.is_empty())
            .map_or(String::new(), |s| format!("，{s}"));
        let extra = self
            .audit
            .map_or(String::new(), |[a, b, _]| format!("，256局通关 {a} → {b}"));
        Ok(Verdict {
            before,
            after,
            passed: reason == "通过",
            detail: format!(
                "{reason}{issue}。训练 {initial} → {score}，{} 组中 {losses} 组退步{diagnostic}，独立测试 {before} → {after}{extra}",
                train
            ),
        })
    }
}
#[cfg(test)]
mod tests;
