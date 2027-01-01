//! One explicit, temporary research request. This module cannot install a plugin.
//! Every suggested digit is independently proved by the game's logic worker.
use crate::conversation::{Request, Session, Update};
use crate::rustlab::{compiler, runtime};
use anyhow::{Result, bail, ensure};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, TryRecvError},
    },
    time::{Duration, Instant},
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Puzzle {
    id: u32,
    board: Vec<i32>,
}
impl Puzzle {
    fn valid(&self) -> bool {
        self.id > 0
            && self.board.len() == 81
            && self.board.contains(&0)
            && self.board.iter().all(|d| (0..=9).contains(d))
    }
}
fn evaluate(answer: &str, puzzle: &Puzzle, stop: &AtomicBool) -> Result<(i32, String)> {
    let code = answer
        .trim()
        .trim_start_matches("\x60\x60\x60rust")
        .trim_matches('\x60')
        .trim();
    let title = code
        .lines()
        .next()
        .and_then(|s| s.strip_prefix("//"))
        .unwrap_or("新的搜索策略")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-')
        .take(18)
        .collect::<String>();
    let wasm = compiler::build(&compiler::compiler()?, code, stop)?;
    let solver = runtime::Solver::new(crate::arcade::SUDOKU, &wasm)?;
    let result = solver.play(&puzzle.board)?;
    ensure!(result.len() == 1, "需要一个候选落点");
    let p = result[0];
    ensure!(
        (1..=809).contains(&p) && p % 10 != 0 && puzzle.board[(p / 10) as usize] == 0,
        "落点无效"
    );
    Ok((p, title))
}
fn request(p: Puzzle, stop: &AtomicBool) -> Result<(i32, String)> {
    ensure!(p.valid());
    compiler::compiler()?;
    let session = Session::new("的标准数独研究助手，仅输出单文件 Rust 算法源码。".into())?;
    session.send(Request{input:format!("标准 9×9 数独，行列和每个3×3宫各含1到9。局面按行排列，0为空。唯一候选、隐单、区块、数组、鱼形、翼形、XY链、ALS-XZ、短强制链已无法继续。请研究一个更强的可复用算法，例如交替推理链、强制网或精确覆盖反证。实现完整 Rust 2021，首行 // 加简短中文算法名。入口 pub fn play(s:&[i32])->Vec<i32>，返回 vec![格号*10+数字] 一个可证明的落点，格号0到80，必须根据输入推导，不能硬编码。不要 main、外部依赖、属性、unsafe、宏定义、mod 或环境文件操作。限制1200万wasmi燃料和16MiB。只返回源码。棋盘 {:?}",p.board),memory:None})?;
    let start = Instant::now();
    loop {
        ensure!(
            !stop.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(118),
            "已取消或超时"
        );
        match session.updates.recv_timeout(Duration::from_millis(60)) {
            Ok(Update::Answer(code)) => return evaluate(&code, &p, stop),
            Ok(Update::Cancelled | Update::Error(_))
            | Err(mpsc::RecvTimeoutError::Disconnected) => bail!("模型不可用"),
            _ => {}
        }
    }
}
pub struct Study {
    id: u32,
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<(i32, String)>,
}
impl Drop for Study {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Study {
    pub fn start(p: Puzzle, offline: bool) -> Option<Self> {
        if !p.valid() {
            return None;
        }
        let id = p.id;
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("sudoku-study".into())
            .stack_size(8 << 20)
            .spawn(move || {
                let result = if offline {
                    evaluate(include_str!("../brain/sudoku-check.rs"), &p, &cancel)
                } else {
                    request(p, &cancel)
                }
                .unwrap_or_else(|_| (-1, "AI 未能给出有效算法，已改用本地验证".into()));
                let _ = tx.send(result);
            })
            .ok()?;
        Some(Self { id, stop, rx })
    }
    pub fn poll(&self) -> Option<String> {
        let (proposal, label) = match self.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(_) => (-1, "AI 不可用".into()),
        };
        let detail = serde_json::json!({"id":self.id,"proposal":proposal,"label":label});
        Some(format!(
            "window.dispatchEvent(new CustomEvent('sudoku-answer',{{detail:{detail}}}))"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_algorithm() -> Result<()> {
        let mut p = Puzzle {
            id: 1,
            board: vec![0; 81],
        };
        let source = "// 测试算法\npub fn play(s:&[i32])->Vec<i32>{vec![s.iter().position(|&v|v==0).unwrap() as i32*10+3]}";
        let stop = AtomicBool::new(false);
        p.board[0] = 5;
        assert!(p.valid());
        assert_eq!(evaluate(source, &p, &stop)?, (13, "测试算法".into()));
        assert!(evaluate("pub fn play(_: &[i32])->Vec<i32>{vec![3]}", &p, &stop).is_err());
        p.board[0] = 10;
        assert!(!p.valid());
        Ok(())
    }
}
