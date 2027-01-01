//! Read the current identity and installed revision only. Never run a driver,
//! turn on learning, or send observations to chat when displaying this view.
use super::{Paired, db, package, validation};
use crate::{
    memory::Memory,
    rhythm::{PACE_MIN_ROUNDS, PACE_MIN_TREND},
    wire::Entry,
};
use anyhow::Result;
use rusqlite::{Connection, params};
use std::fmt::Write;

pub fn report(g: &Entry, m: &Memory) -> Result<String> {
    let pkg = package(&g.id)?;
    let play = recent(m, &g.id, &pkg.version)?;
    let training = trials(&db()?, &m.scope, &pkg.id, &pkg.version)?;
    Ok(format!(
        "{} · 学习报告 · v{}\n{play}\n{training}",
        g.name, pkg.version
    ))
}

fn recent(m: &Memory, game: &str, version: &str) -> Result<String> {
    let tx = m.db.unchecked_transaction()?;
    let active = m.learns_play()?;
    let Some(history) = crate::rhythm::pace::History::read(&tx, &m.scope, game, version)? else {
        return Ok(if active {
            "尚无有效对局 · 已开启学习，等待完整协作结算"
        } else {
            "尚无有效对局 · 学习已关闭，可用 /play 开启陪玩学习"
        }
        .into());
    };
    if history.invalid {
        return Ok(if active {
            "实战记录异常，恢复默认，未采用个性化建议"
        } else {
            "实战记录异常，已停用"
        }
        .into());
    }
    let rounds = history.rounds;
    let trend = history.trend;
    let next = if !active {
        "已停用，保留历史".into()
    } else if rounds < PACE_MIN_ROUNDS {
        format!("继续观察，至少需要 {PACE_MIN_ROUNDS} 局")
    } else if let Some(rate) = history.next(active) {
        format!("可用于新局，建议节奏 {rate}")
    } else {
        format!("恢复默认，启用门槛 {PACE_MIN_TREND}%")
    };
    let mut out = format!("实战累计 {rounds} 局 · 加权趋势 {trend}% · {next}");
    let rows = &history.rows;
    if let Some(last) = rows.first() {
        let count = rows.len();
        let wins = rows.iter().map(|r| r.won).sum::<i64>();
        let samples = rows.iter().map(|r| r.samples).sum::<i64>();
        let sent = rows.iter().filter(|r| r.applied.is_some()).count();
        let sent_wins = rows
            .iter()
            .filter(|r| r.applied.is_some())
            .map(|r| r.won)
            .sum::<i64>();
        write!(
            out,
            "\n近局记录 {wins}/{count} 胜 · {samples} 次采样 · 最近一次观测 {}，开局下发 {}",
            last.measured,
            last.applied
                .map_or_else(|| "默认".into(), |v| v.to_string())
        )?;
        if sent > 0 {
            write!(out, "\n个性化 {sent_wins}/{sent} 胜")?;
            if sent < count {
                write!(out, "，默认 {}/{} 胜", wins - sent_wins, count - sent)?;
            }
            out.push_str("（非随机分组，仅供观察）");
            let distance = rows
                .iter()
                .filter_map(|r| r.applied.map(|p| (p - r.measured).abs()))
                .sum::<i64>();
            write!(
                out,
                "\n下发与观测平均相差 {:.1} 点 · 仅统计下发过节奏的 {sent} 局",
                distance as f64 / sent as f64
            )?;
        }
        let metric = match game {
            "whale-maker" => "移动占比越高，搭档倾向多领跑一点",
            "dafeiyu" => "行动节奏越高，搭档等待时间越短",
            "tide-rescue" => "换道比例越高，搭档越倾向预判换道",
            _ => "节奏含义由该游戏定义",
        };
        write!(out, "\n长期节奏 {} · {metric}", history.baseline)?;
        if active {
            out.push_str(if history.fast {
                " · 快速跟随已开启"
            } else {
                " · 快速跟随已关闭"
            });
        }
        if let Some(shift) = &history.shift {
            if shift.confirmed() {
                write!(
                    out,
                    "\n连续 {} 局节奏变化 · 此前 3 局中位数 {} → 最近 3 局 {}",
                    shift.count, shift.before, shift.now
                )?;
                if let Some(rate) = history.next(active) {
                    let delta = rate - history.baseline;
                    if delta != 0 {
                        write!(out, " · 本次建议修正 {delta:+} 点")?;
                    }
                }
            } else {
                write!(
                    out,
                    "\n节奏变化观察中 · 连续 {}/{} 局，暂不加快调整",
                    shift.count, shift.required
                )?;
                if shift.required > 3 {
                    out.push_str("（参考局数有限或近期往返变化）");
                }
            }
        }
    } else {
        out.push_str("\n暂无近局明细，旧记录仅保留汇总");
    }
    tx.commit()?;
    Ok(out)
}

fn describe(label: &str, g: &Paired) -> String {
    format!(
        "{label} {} 局 {} → {}（升 {} 平 {} 降 {}）",
        g.total,
        g.before,
        g.after,
        g.gains,
        g.total - g.gains - g.losses,
        g.losses
    )
}

fn trials(db: &Connection, actor: &str, driver: &str, version: &str) -> Result<String> {
    let tx = db.unchecked_transaction()?;
    let trained:bool=tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM skills WHERE actor=? AND driver=? AND version=? AND params!='null')",
        params![actor,driver,version],|r|r.get(0))?;
    let mut out = format!("模拟训练 · {}策略", if trained { "已训练" } else { "基础" });
    let mut stmt = tx.prepare(
        "SELECT t.status,t.baseline=t.candidate,e.exhaustive,
        t.before,t.after,e.fit_n,e.fit_wins,e.fit_losses,
        t.control,t.held,e.held_n,e.held_wins,e.held_losses
        FROM driver_trials t LEFT JOIN driver_evidence e ON e.trial=t.id
        WHERE t.actor=? AND t.driver=? AND t.version=? ORDER BY t.id DESC LIMIT 6",
    )?;
    let mut rows = stmt.query(params![actor, driver, version])?;
    let mut empty = true;
    while let Some(row) = rows.next()? {
        if empty {
            out.push_str(" · 最近记录（新到旧）");
            empty = false;
        }
        let status: String = row.get(0)?;
        let label = match status.as_str() {
            "accepted" => "已采用",
            "rollback" => "执行回退",
            "reverted" => "采用后已撤回",
            "rejected" => "保留原策略",
            _ => "未知结果",
        };
        write!(out, "\n{label}")?;
        let Some(exhaustive) = row.get::<_, Option<bool>>(2)? else {
            out.push_str(" · 旧记录缺少分组证据");
            continue;
        };
        let group = |i: usize| -> rusqlite::Result<Paired> {
            Ok(Paired {
                before: row.get(i)?,
                after: row.get(i + 1)?,
                total: row.get(i + 2)?,
                gains: row.get(i + 3)?,
                losses: row.get(i + 4)?,
            })
        };
        let fit = group(3)?;
        let held = group(8)?;
        if status == "rejected"
            && let Some(reason) = validation::rejection(row.get(1)?, exhaustive, &fit, &held)
        {
            write!(out, " · {reason}")?;
        }
        write!(
            out,
            " · {}\n{}，{}",
            if exhaustive { "枚举" } else { "随机抽样" },
            describe("对照", &fit),
            describe("留出", &held)
        )?;
    }
    if empty {
        out.push_str(" · 暂无训练记录");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::{prior, record_with_pace, rollback_target, setup};
    use serde_json::json;

    #[test]
    fn bounded_rounds_do_not_reactivate_or_cross_identities() -> Result<()> {
        let mut m = Memory::open(std::path::Path::new(":memory:"), "whale/project")?;
        let game = "whale-maker";
        assert!(recent(&m, game, "1")?.contains("学习已关闭"));
        assert!(!m.learns_play()?);
        m.play_command("开启陪玩学习")?;
        let key = prior(&m, game, "1")?.unwrap().0;
        for i in 1..=16 {
            let sample = json!({"pace":i,"samples":5,"won":i>5});
            record_with_pace(&m, game, "1", &key, &sample, (i > 10).then_some(14))?;
        }
        let text = recent(&m, game, "1")?;
        for part in [
            "16 局",
            "11/12 胜",
            "60 次采样",
            "观测 16",
            "开局下发 14",
            "个性化 6/6 胜",
            "默认 5/6 胜",
        ] {
            assert!(text.contains(part), "{text}");
        }
        let count = |m: &Memory| {
            m.db.query_row("SELECT count(*) FROM pace_recent", [], |r| {
                r.get::<_, i64>(0)
            })
        };
        assert_eq!(count(&m)?, 12);
        assert!(recent(&m, game, "2")?.contains("尚无有效对局"));
        assert!(recent(&m, "dafeiyu", "1")?.contains("尚无有效对局"));
        m.scope = "maple/project".into();
        assert!(recent(&m, game, "1")?.contains("尚无有效对局"));
        m.scope = "whale/project".into();
        m.play_command("关闭陪玩学习")?;
        assert!(recent(&m, game, "1")?.contains("已停用"));
        m.play_command("开启陪玩学习")?;
        record_with_pace(
            &m,
            game,
            "1",
            &key,
            &json!({"pace":99,"samples":4,"won":true}),
            None,
        )?;
        assert_eq!(recent(&m, game, "1")?, text);
        m.clear()?;
        assert_eq!(count(&m)?, 0);
        Ok(())
    }

    #[test]
    fn launch_and_reports_use_the_same_scoped_reversible_adjustment() -> Result<()> {
        let mut m = Memory::open(std::path::Path::new(":memory:"), "whale/rehearsal")?;
        let game = "tide-rescue";
        m.play_command("开启陪玩学习")?;
        let key = prior(&m, game, "1")?.unwrap().0;
        let add = |m: &Memory, rate, won| -> Result<()> {
            let applied = prior(m, game, "1")?.unwrap().1;
            record_with_pace(
                m,
                game,
                "1",
                &key,
                &json!({"pace":rate,"samples":11,"won":won}),
                applied,
            )
        };
        for _ in 0..5 {
            add(&m, 9, true)?;
        }
        for i in 1..=2 {
            add(&m, 100, true)?;
            assert!(recent(&m, game, "1")?.contains(&format!("连续 {i}/3 局")));
        }
        add(&m, 100, true)?;
        assert_eq!(prior(&m, game, "1")?.unwrap().1, Some(62));
        assert!(m.play_command("开启快速跟随")?.contains("快速跟随已开启"));
        // Baseline 9 -> 32 -> 49 -> 62 remains available to an old build.
        assert_eq!(prior(&m, game, "1")?.unwrap().1, Some(82));
        assert!(m.play_command("陪玩习惯")?.contains("近期调整至 82"));
        let text = recent(&m, game, "1")?;
        for keyword in [
            "建议节奏 82",
            "长期节奏 62",
            "修正 +20 点",
            "平均相差 35.0 点",
            "换道比例",
        ] {
            assert!(text.contains(keyword), "{text}");
        }
        assert_eq!(prior(&m, game, "2")?.unwrap().1, None);
        m.scope = "maple/rehearsal".into();
        assert!(prior(&m, game, "1")?.is_none());
        m.scope = "whale/another".into();
        assert!(recent(&m, game, "1")?.contains("尚无有效对局"));
        m.scope = "whale/rehearsal".into();
        m.play_command("关闭快速跟随")?;
        assert_eq!(prior(&m, game, "1")?.unwrap().1, Some(62));
        m.play_command("开启快速跟随")?;
        add(&m, 100, false)?;
        assert_eq!(prior(&m, game, "1")?.unwrap().1, Some(62));
        assert!(!recent(&m, game, "1")?.contains("修正"));
        add(&m, 100, false)?;
        assert_eq!(prior(&m, game, "1")?.unwrap().1, None);
        m.play_command("关闭陪玩学习")?;
        assert!(prior(&m, game, "1")?.is_none());
        assert!(m.play_command("开启快速跟随")?.contains("请先"));
        assert!(m.play_command("开启陪玩学习")?.contains("快速跟随已关闭"));
        m.play_command("忘记陪玩习惯")?;
        assert!(recent(&m, game, "1")?.contains("尚无有效对局"));
        Ok(())
    }

    #[test]
    fn report_cannot_use_invalid_or_future_measurements() -> Result<()> {
        let m = Memory::open(std::path::Path::new(":memory:"), "owner")?;
        m.play_command("开启陪玩学习")?;
        m.db.execute_batch(
            "INSERT INTO driver_pace VALUES('owner','g','v',3,70,100);
            INSERT INTO pace_recent VALUES('owner','g','v',3,1,5,55,42);
            INSERT INTO pace_recent VALUES('owner','g','v',4,1,5,2,3);",
        )?;
        let text = recent(&m, "g", "v")?;
        assert!(text.contains("观测 55，开局下发 42"));
        assert_eq!(prior(&m, "g", "v")?.unwrap().1, Some(70));
        m.db.execute("UPDATE pace_recent SET samples=0 WHERE round_no=3", [])?;
        assert!(recent(&m, "g", "v")?.contains("异常"));
        assert_eq!(prior(&m, "g", "v")?.unwrap().1, None);
        Ok(())
    }

    #[test]
    fn snapshots_cannot_be_fabricated_or_partially_committed() -> Result<()> {
        let m = Memory::open(std::path::Path::new(":memory:"), "whale/project")?;
        m.db.execute(
            "INSERT INTO driver_pace VALUES(?,?,?,9,50,74)",
            params![m.scope, "g", "1"],
        )?;
        assert!(recent(&m, "g", "1")?.contains("旧记录仅保留汇总"));
        m.play_command("开启陪玩学习")?;
        let key = prior(&m, "g", "1")?.unwrap().0;
        m.db.execute_batch("CREATE TRIGGER failure BEFORE INSERT ON pace_recent BEGIN SELECT RAISE(ABORT,'fixture'); END;")?;
        let sample = json!({"pace":87,"samples":4,"won":true});
        assert!(record_with_pace(&m, "g", "1", &key, &sample, Some(50)).is_err());
        assert!(recent(&m, "g", "1")?.contains("累计 9 局"));
        m.db.execute_batch("DROP TRIGGER failure")?;
        record_with_pace(&m, "g", "1", &key, &sample, Some(50))?;
        m.play_command("忘记陪玩习惯")?;
        assert_eq!(
            m.db.query_row("SELECT count(*) FROM pace_recent", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        Ok(())
    }

    #[test]
    fn trial_legacy_rejection_and_rollback_anchor() -> Result<()> {
        let db = Connection::open_in_memory()?;
        setup(&db)?;
        db.execute_batch("INSERT INTO driver_trials(id,actor,driver,version,baseline,candidate,before,after,control,held,status)
            VALUES (1,'whale/project','adapter.g','1','null','[357]',2,5,4,6,'accepted'),
                   (2,'whale/project','adapter.g','1','[357]','[999]',5,8,6,9,'rejected');
            INSERT INTO driver_evidence VALUES(2,1,4,2,0,5,2,1);")?;
        let actor = "whale/project";
        let id = "adapter.g";
        let text = trials(&db, actor, id, "1")?;
        for part in [
            "旧记录缺少分组证据",
            "留出组枚举关卡出现退步",
            "留出 5 局 6 → 9（升 2 平 2 降 1）",
        ] {
            assert!(text.contains(part), "{text}");
        }
        assert!(!text.contains("357") && !text.contains("999") && !text.contains(actor));
        assert!(trials(&db, "maple/project", id, "1")?.contains("暂无训练记录"));
        assert!(trials(&db, actor, id, "2")?.contains("暂无训练记录"));
        assert!(rollback_target(&db, actor, id, "1", &json!([999])).is_err());
        assert_eq!(
            rollback_target(&db, actor, id, "1", &json!([357]))?,
            (1, "null".into())
        );
        Ok(())
    }
}
