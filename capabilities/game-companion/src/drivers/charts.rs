//! Explicit, scoped projections only. No parameters, timestamps, actor identifiers,
//! project names, game state or instructions are copied into the chart.
pub use super::chart_offer::revoke;
use super::{Paired, RECENT_LIMIT, chart_offer, db, package};
use crate::{memory::Memory, wire::Entry};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use std::fmt::Write;

pub const HELP: &str = "实战图或导出实战 加游戏名，可再指定最近 2–12 局。评测图或导出评测 加游戏名，可再指定最近第 1–6 次评测。\n图表先生成一次性草稿，需 /tools 接收图表。导出只保存 CSV。撤销图表草稿 会清理当前范围所有待领取图表。";

struct Chart {
    kind: &'static str,
    title: String,
    csv: String,
    summary: String,
}

pub fn export(g: &Entry, m: &Memory, action: &str, count: Option<usize>) -> Result<String> {
    let pkg = package(&g.id)?;
    // Keep user-controlled text, delimiters and formula-shaped labels out of CSV.
    let name: String = g
        .name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(16)
        .collect();
    let label = format!("{name} v{}", pkg.version);
    ensure!(label.len() <= 96 && pkg.version.len() <= 24, "游戏版本过长");
    let chart = match action {
        "实战图" | "导出实战" => recent(m, &g.id, &pkg.version, &label, count)?,
        "评测图" | "导出评测" => trial(
            &db()?,
            &m.scope,
            &pkg.id,
            &pkg.version,
            &label,
            count.unwrap_or(1),
        )?,
        _ => bail!("未知图表操作"),
    };
    let delivery = if action.starts_with("导出") {
        chart_offer::csv(&m.scope, chart.kind, &chart.csv)?
    } else {
        chart_offer::offer(&m.scope, chart.kind, &chart.title, &chart.csv)?
    };
    Ok(format!("{}\n{}\n{delivery}", chart.title, chart.summary))
}

fn recent(
    m: &Memory,
    game: &str,
    version: &str,
    label: &str,
    requested: Option<usize>,
) -> Result<Chart> {
    let limit = requested.unwrap_or(RECENT_LIMIT as usize);
    ensure!(
        (2..=RECENT_LIMIT as usize).contains(&limit),
        "实战范围须为 2 至 {RECENT_LIMIT} 局"
    );
    // One statement observes a consistent snapshot even if a game just ended.
    let mut q = m.db.prepare(
        "SELECT p.rounds,r.round_no,r.won,r.samples,r.measured,r.applied
         FROM driver_pace p JOIN pace_recent r USING(scope,driver,version)
         WHERE p.scope=? AND p.driver=? AND p.version=?
         AND r.round_no>p.rounds-? AND r.round_no<=p.rounds ORDER BY r.round_no",
    )?;
    let mut rows = q.query(params![m.scope, game, version, limit as i64])?;
    let mut csv = format!("实战 {label} 局次与开局设置,观测节奏");
    let (mut total, mut first, mut last, mut applied, mut won, mut n) = (0, 0, 0, 0, 0, 0usize);
    while let Some(row) = rows.next()? {
        total = row.get::<_, i64>(0)?;
        let index = row.get::<_, i64>(1)?;
        let win = row.get::<_, i64>(2)?;
        let samples = row.get::<_, i64>(3)?;
        let pace = row.get::<_, i64>(4)?;
        let initial = row.get::<_, Option<i64>>(5)?;
        ensure!(
            (1..=999999999999i64).contains(&index)
                && (0..=1).contains(&win)
                && (3..=100000).contains(&samples)
                && (0..=100).contains(&pace)
                && initial.is_none_or(|p| (0..=100).contains(&p)),
            "实战记录不完整或数值越界"
        );
        if n == 0 {
            first = index
        } else {
            ensure!(last + 1 == index, "局次不连续，不能连线")
        };
        let start = if let Some(p) = initial {
            applied += 1;
            format!("下发{p}")
        } else {
            "默认".into()
        };
        let result = if win == 1 { "胜" } else { "负" };
        writeln_csv(
            &mut csv,
            format_args!("第{index}局·{result}·{start}·{samples}次采样,{pace}"),
        )?;
        won += win;
        last = index;
        n += 1;
    }
    ensure!(
        n >= 2 && total == last,
        "当前版本缺少至少两局连续实战明细，不会从旧汇总推算"
    );
    if let Some(expected) = requested {
        ensure!(n == expected, "只有 {n} 局可用，请缩小指定范围")
    }
    Ok(Chart {
        kind: "linechart",
        title: format!("{label} · 实战节奏 · 第{first}至{last}局"),
        csv,
        summary: format!("{n} 局中 {won} 胜，个性化下发 {applied} 局。分组非随机，仅供观察。"),
    })
}

fn writeln_csv(body: &mut String, line: std::fmt::Arguments<'_>) -> Result<()> {
    body.push('\n');
    body.write_fmt(line)?;
    Ok(())
}

fn checked(group: &Paired) -> Result<()> {
    let n = group.total;
    ensure!(
        (3..=61).contains(&n)
            && (0..=n).contains(&group.gains)
            && (0..=n - group.gains).contains(&group.losses)
            && (-100000 * n..=100000 * n).contains(&group.before)
            && (-100000 * n..=100000 * n).contains(&group.after),
        "分组证据越界"
    );
    let delta = group.after - group.before;
    ensure!(
        (group.gains - 200000 * group.losses..=200000 * group.gains - group.losses)
            .contains(&delta),
        "分组总分与进退局数矛盾"
    );
    Ok(())
}

fn trial(
    db: &Connection,
    scope: &str,
    game: &str,
    version: &str,
    label: &str,
    nth: usize,
) -> Result<Chart> {
    ensure!((1..=6).contains(&nth), "评测序号须为 1 至 6，1 为最新一次");
    // Don't silently skip a missing or older record and return a different trial.
    let mut stmt = db.prepare(
        "SELECT t.status,e.exhaustive,
         t.before,t.after,e.fit_n,e.fit_wins,e.fit_losses,
         t.control,t.held,e.held_n,e.held_wins,e.held_losses
         FROM driver_trials t LEFT JOIN driver_evidence e ON e.trial=t.id
         WHERE t.actor=? AND t.driver=? AND t.version=? ORDER BY t.id DESC LIMIT 1 OFFSET ?",
    )?;
    let (status, flag, groups) = stmt
        .query_row(params![scope, game, version, (nth - 1) as i64], |row| {
            let group = |i: usize| -> rusqlite::Result<Paired> {
                Ok(Paired {
                    before: row.get(i)?,
                    after: row.get(i + 1)?,
                    total: row.get(i + 2)?,
                    gains: row.get(i + 3)?,
                    losses: row.get(i + 4)?,
                })
            };
            let flag: Option<i64> = row.get(1)?;
            let groups = if flag.is_some() {
                Some([group(2)?, group(7)?])
            } else {
                None
            };
            Ok((row.get::<_, String>(0)?, flag, groups))
        })
        .optional()?
        .context("当前档案和驱动版本没有该次评测")?;
    let [fit, held] = groups.context("旧评测缺少分组证据，无法作图")?;
    checked(&fit)?;
    checked(&held)?;
    let source = match flag {
        Some(1) if fit.total + held.total <= 64 => "枚举",
        Some(0) if fit.total == 24 && held.total == 24 => "随机抽样",
        _ => bail!("评测分组大小不符合记录类型"),
    };
    let (decision, before, after) = match status.as_str() {
        "accepted" => ("已采用", "基线", "候选"),
        "reverted" => ("采用后已撤回", "基线", "候选"),
        "rejected" => ("保留原策略", "基线", "候选"),
        "rollback" => ("执行回退", "回退前", "回退目标"),
        _ => bail!("无法辨认评测状态"),
    };
    let title = format!("{label} · 模拟{source} · 最近第{nth}次 · {decision}");
    let mut csv = format!("模拟 {label} {decision} {source},{before}均分,{after}均分");
    for (name, g) in [("对照", fit), ("留出", held)] {
        let n = g.total as f64;
        writeln_csv(
            &mut csv,
            format_args!(
                "{name} {}局·升{}平{}降{},{:.4},{:.4}",
                g.total,
                g.gains,
                g.total - g.gains - g.losses,
                g.losses,
                g.before as f64 / n,
                g.after as f64 / n
            ),
        )?;
    }
    Ok(Chart {
        kind: "columnchart",
        title,
        csv,
        summary: "同次配对评测，每组按样本数折算均分，保留四位小数。不能推算实战胜率。".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::{prior, record_with_pace, setup};
    use serde_json::json;

    #[test]
    fn projects_only_latest_contiguous_rows_and_does_not_fill_old_summaries() -> Result<()> {
        let m = Memory::open(std::path::Path::new(":memory:"), "whale/fixture")?;
        m.play_command("开启陪玩学习")?;
        let grant = prior(&m, "game", "1")?.unwrap().0;
        for i in 1..=16 {
            record_with_pace(
                &m,
                "game",
                "1",
                &grant,
                &json!({"pace":i,"samples":5,"won":i%2==0}),
                if i % 3 == 0 { Some(77) } else { None },
            )?;
        }
        let all = recent(&m, "game", "1", "测试", None)?;
        assert_eq!(all.csv.lines().count(), 13);
        let last = recent(&m, "game", "1", "测试", Some(2))?;
        assert_eq!(
            last.csv,
            "实战 测试 局次与开局设置,观测节奏\n第15局·负·下发77·5次采样,15\n第16局·胜·默认·5次采样,16"
        );
        assert!(recent(&m, "game", "2", "测试", None).is_err());
        assert!(recent(&m, "other", "1", "测试", None).is_err());
        m.db.execute("DELETE FROM pace_recent WHERE round_no=14", [])?;
        assert!(recent(&m, "game", "1", "测试", None).is_err());
        assert!(recent(&m, "game", "1", "测试", Some(2)).is_ok());
        m.db.execute("DELETE FROM pace_recent", [])?;
        assert!(recent(&m, "game", "1", "测试", None).is_err());
        Ok(())
    }

    #[test]
    fn selected_trial_must_have_coherent_paired_evidence() -> Result<()> {
        let db = Connection::open_in_memory()?;
        setup(&db)?;
        db.execute_batch(
            "INSERT INTO driver_trials(id,actor,driver,version,before,after,control,held,status)
            VALUES (1,'a','g','1',-10,5,40,36,'rollback'),
                   (2,'a','g','1',2,5,3,4,'accepted'),
                   (3,'b','g','1',2,5,3,4,'accepted');
            INSERT INTO driver_evidence VALUES(1,1,3,3,0,4,0,1);",
        )?;
        let pick = |nth| trial(&db, "a", "g", "1", "游戏", nth);
        assert!(pick(1).is_err());
        assert!(pick(3).is_err());
        let chart = pick(2)?;
        assert!(chart.csv.contains("回退前均分,回退目标均分"));
        assert!(chart.csv.contains("对照 3局·升3平0降0,-3.3333,1.6667"));
        assert!(chart.csv.contains("留出 4局·升0平3降1,10.0000,9.0000"));
        db.execute("UPDATE driver_evidence SET held_losses=0", [])?;
        assert!(pick(2).is_err());
        db.execute("UPDATE driver_evidence SET held_losses=1,exhaustive=0", [])?;
        assert!(pick(2).is_err());
        db.execute("UPDATE driver_evidence SET fit_n=24,held_n=24", [])?;
        assert!(pick(2)?.title.contains("随机抽样"));
        db.execute("UPDATE driver_evidence SET fit_n=-1", [])?;
        assert!(pick(2).is_err());
        Ok(())
    }
}
