use crate::policy_lab::{Case, Curriculum};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Row(pub usize, pub u8, pub bool, pub f64, pub f64, pub u64);
impl Row {
    fn mask(&self) -> u64 {
        self.5 | (1 << (50 + self.0))
    }
    fn features(&self) -> Vec<i16> {
        vec![
            self.5.count_ones() as i16 * 10,
            i16::from(self.1) + i16::from(self.2) * 3,
        ]
    }
}
#[derive(Deserialize)]
struct Table {
    keys: Vec<String>,
    rows: Vec<Row>,
}
pub struct Solver {
    data: Table,
    columns: Vec<Vec<usize>>,
}
impl Solver {
    pub fn new() -> Result<Self> {
        let data: Table = serde_json::from_str(include_str!(
            "../../../capabilities/game-companion/assets/calendar/rows.json"
        ))?;
        ensure!(data.keys.len() == 50);
        let mut columns = vec![Vec::new(); 61];
        for (j, r) in data.rows.iter().enumerate() {
            for (i, c) in columns.iter_mut().enumerate() {
                if (1 << i) & r.mask() != 0 {
                    c.push(j);
                }
            }
        }
        Ok(Self { data, columns })
    }
    fn bits(&self, keys: &[String]) -> Result<u64> {
        let mut mask = 0;
        for key in keys {
            let k = self
                .data
                .keys
                .iter()
                .position(|x| x == key)
                .context("未知格子")?;
            ensure!(mask & (1 << k) == 0);
            mask |= 1 << k;
        }
        Ok(mask)
    }
    fn search(&self, used: u64, path: &mut Vec<Row>, budget: &mut u32) -> bool {
        if used.count_ones() == 61 {
            return true;
        }
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        let mut best = usize::MAX;
        let mut col = 0;
        for (i, rows) in self.columns.iter().enumerate() {
            if used & (1 << i) != 0 {
                continue;
            }
            let mut count = 0;
            for j in rows {
                if self.data.rows[*j].mask() & used == 0 {
                    count += 1;
                    if count >= best {
                        break;
                    }
                }
            }
            if count == 0 {
                return false;
            }
            if count < best {
                best = count;
                col = i;
            }
        }
        for j in &self.columns[col] {
            let r = self.data.rows[*j];
            if r.mask() & used == 0 {
                path.push(r);
                if self.search(used | r.mask(), path, budget) {
                    return true;
                }
                path.pop();
                if *budget == 0 {
                    break;
                }
            }
        }
        false
    }
    pub fn solve(&self, board: &Value) -> Result<Vec<Row>> {
        let targets: Vec<String> = serde_json::from_value(board["targets"].clone())?;
        let pieces: Vec<Vec<String>> = serde_json::from_value(board["pieces"].clone())?;
        ensure!(targets.len() == 3 && pieces.len() == 11);
        let mut mask = self.bits(&targets)?;
        for (i, keys) in pieces.iter().enumerate() {
            if keys.is_empty() {
                continue;
            }
            let placed = self.bits(keys)?;
            ensure!(mask & placed == 0 && self.data.rows.iter().any(|r| r.0 == i && r.5 == placed));
            mask |= placed | (1 << (50 + i));
        }
        let mut solution = vec![];
        ensure!(
            self.search(mask, &mut solution, &mut 180000),
            "未找到能保留当前摆法的解，试试挪动最后一块。"
        );
        Ok(solution)
    }
    pub fn curriculum(&self) -> Result<Curriculum> {
        let mut cases = vec![];
        for i in 0..90 {
            let (m, d, w) = (1 + i % 12, 1 + (i * 11) % 28, (i * 3) % 7);
            let targets = [
                format!("month:{m}"),
                format!("day:{d}"),
                format!("weekday:{w}"),
            ];
            let mut solution = vec![];
            if !self.search(self.bits(&targets)?, &mut solution, &mut 35000) {
                continue;
            }
            let key = format!("{m}/{d}/{w}");
            let c = case(&solution, key);
            if cases.iter().any(|v: &Case| v.actions == c.actions) {
                continue;
            }
            cases.push(c);
            if cases.len() == 32 {
                break;
            }
        }
        ensure!(cases.len() == 32, "测试布局不足 {}", cases.len());
        let hold = cases.split_off(16);
        Ok(Curriculum {
            features: vec!["coverage".into(), "turn_work".into()],
            train: cases,
            hold,
        })
    }
}
pub fn case(rows: &[Row], key: String) -> Case {
    let actions = rows.iter().map(Row::features).collect::<Vec<_>>();
    let reward = actions.iter().map(|a| a[0]).collect();
    Case {
        key,
        actions,
        reward,
    }
}
