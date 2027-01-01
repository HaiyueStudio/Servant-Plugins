//! Keep only outcome counters and one numeric decision per session. Never persist raw input.
use super::*;
use crate::policy_lab::{Case, Curriculum, Program, Report as Score};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub(super) struct Round {
    #[serde(default)]
    frames: i64,
    #[serde(skip)]
    participation: Option<adaptive::Participation>,
    row: Case,
    score: u64,
    positive: u64,
    negative: u64,
    damaged: u64,
    laser: u64,
    cleared: u64,
    #[serde(default)]
    wide: u64,
    #[serde(default)]
    limited: u64,
}
impl Round {
    fn comparable(&self, id: &str) -> bool {
        id != "local.cube" || self.positive + self.negative == 3
    }
    pub fn parse(v: &Value) -> Option<Self> {
        let d = &v["details"];
        // A complete series of audited turns is more stable than a frame threshold on a 30 Hz display.
        let audited =
            v["feedback"]["key"] == "turns" && d["checks"].as_u64().unwrap_or_default() >= 14;
        if v["auto"].as_u64()? < if audited { 60 } else { 240 } {
            return None;
        }
        let count = |n: &Value| n.as_u64().unwrap_or(0).min(1_000_000);
        let row: Case = serde_json::from_value(if d["sample"].is_object() {
            d["sample"].clone()
        } else {
            v["feedback"].clone()
        })
        .ok()?;
        row.validate(3).ok()?;
        if row.actions.len() != 3 || row.reward.iter().any(|r| !(0..=32).contains(r)) {
            return None;
        }
        Some(Self {
            participation: serde_json::from_value(d["participation"].clone()).ok(),
            frames: count(&v["auto"]) as i64,
            row,
            score: count(&v["score"]),
            positive: count(&d["wins"]) + count(&v["falls"]),
            negative: count(&d["losses"]),
            damaged: count(&d["hits"]["laser"])
                + count(&d["hits"]["near"])
                + count(&d["hits"]["other"]),
            laser: count(&d["laserHits"]),
            wide: count(&d["wide"]),
            limited: count(&d["limited"]),
            cleared: count(&d["cleared"]),
        })
    }
}

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS practice(
        n INTEGER PRIMARY KEY AUTOINCREMENT,hash TEXT REFERENCES builds ON DELETE CASCADE,
        actor TEXT NOT NULL,origin TEXT NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS saved_play (session TEXT PRIMARY KEY,n INTEGER UNIQUE REFERENCES practice(n) ON DELETE CASCADE);
        CREATE INDEX IF NOT EXISTS practice_actor ON practice(hash,actor,n);
        CREATE TABLE IF NOT EXISTS autolearn(provider TEXT REFERENCES providers(id) ON DELETE CASCADE,actor TEXT,PRIMARY KEY(provider,actor));")?;
    growth::init(db)?;
    training::init(db)?;
    Ok(())
}
pub(super) fn migrate(db: &Connection, new: &str, old: Option<&str>) -> Result<()> {
    growth::migrate(db, new, old)?;
    db.execute("DELETE FROM practice WHERE hash=?", [new])?;
    if let Some(h) = old {
        db.execute("INSERT INTO practice(hash,actor,origin,data) SELECT ?,actor,origin,data FROM practice WHERE hash=? ORDER BY n",[new,h])?;
    }
    Ok(())
}
pub(super) fn forget(db: &Connection, id: &str, actor: &str) -> Result<()> {
    training::erase(db, id, actor)?;
    db.execute("DELETE FROM course_pref WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,id])?;
    db.execute("DELETE FROM trajectory WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,id])?;
    db.execute("DELETE FROM failed_probe WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,id])?;
    db.execute(
        "DELETE FROM career WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",
        [actor, id],
    )?;
    db.execute(
        "DELETE FROM practice WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",
        [actor, id],
    )?;
    db.execute(
        "DELETE FROM autolearn WHERE actor=? AND provider=?",
        [actor, id],
    )?;
    Ok(())
}
fn enabled(db: &Connection, id: &str, actor: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM autolearn WHERE provider=? AND actor=?)",
        [id, actor],
        |r| r.get(0),
    )?)
}
fn rounds(db: &Connection, h: &str, actor: &str, all: bool) -> Result<Vec<(i64, Round)>> {
    let mut q=db.prepare("SELECT n,data FROM practice WHERE hash=? AND actor=? AND (? OR origin=hash) ORDER BY n DESC LIMIT 12")?;
    q.query_map(params![h, actor, all], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
    })?
    .map(|r| {
        let (n, s) = r?;
        Ok((n, serde_json::from_str(&s)?))
    })
    .collect()
}
pub(super) struct Lesson {
    pub rows: Vec<Case>,
    pub reverse: bool,
    pub revision: String,
    pub proof: Value,
}
pub(super) fn lesson(db: &Connection, h: &str, actor: &str) -> Result<Lesson> {
    let rows = rounds(db, h, actor, false)?;
    ensure!(
        rows.len() >= 2,
        "需要至少两局自动操作记录，或在游戏中记录偏好"
    );
    let revision = format!("auto-{}", rows[0].0);
    let pos: u64 = rows.iter().map(|(_, r)| r.positive).sum();
    let neg: u64 = rows.iter().map(|(_, r)| r.negative).sum();
    ensure!(
        pos.abs_diff(neg) >= 2
            && rows
                .iter()
                .filter(|(_, r)| r.positive + r.negative > 0)
                .count()
                >= 2,
        "多局证据不足，暂时保持原策略"
    );
    let proof = json!({"wide":rows.iter().map(|(_,r)|r.wide).sum::<u64>(),"limited":rows.iter().map(|(_,r)|r.limited).sum::<u64>(),"sessions":rows.len(),"positive":pos,"negative":neg,"damage":rows.iter().map(|(_,r)|r.damaged).sum::<u64>()});
    let rows = rows
        .into_iter()
        .map(|(n, r)| Case {
            key: format!("session-{n}"),
            ..r.row
        })
        .collect();
    Ok(Lesson {
        rows,
        reverse: neg > pos,
        revision,
        proof,
    })
}
pub(super) fn current_revision(db: &Connection, h: &str, actor: &str) -> Result<Option<String>> {
    let n: Option<i64> = db.query_row(
        "SELECT max(n) FROM practice WHERE hash=? AND origin=hash AND actor=?",
        [h, actor],
        |r| r.get(0),
    )?;
    Ok(n.map(|v| format!("auto-{v}")))
}
impl Store {
    pub fn review_play(&self, actor: &str, toggle: Option<bool>) -> Result<String> {
        let r = self.selected()?.context("请先切换到支持复盘的陪玩插件")?;
        ensure!(
            matches!(
                r.id.as_str(),
                "local.maze"
                    | "local.strike"
                    | "local.ink"
                    | "local.race"
                    | "local.fruit"
                    | "local.arena"
                    | "local.cube"
                    | "local.paper"
            ),
            "此游戏暂未接入复盘"
        );
        if let Some(on) = toggle {
            let tx = self.db.unchecked_transaction()?;
            valid_route(&tx, &r)?;
            if on {
                tx.execute(
                    "INSERT OR IGNORE INTO autolearn(provider,actor) VALUES(?,?)",
                    [&r.id, actor],
                )?;
                player::resume(&tx, &r, actor)?;
            } else {
                tx.execute(
                    "DELETE FROM autolearn WHERE provider=? AND actor=?",
                    [&r.id, actor],
                )?;
                tx.execute("UPDATE study SET due=0,lease=0,revision=NULL WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
                tx.execute("DELETE FROM study_retry WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
                tx.execute("DELETE FROM study_owner WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
            }
            tx.commit()?;
        }
        let on = enabled(&self.db, &r.id, actor)?;
        let all = rounds(&self.db, &r.hash, actor, true)?;
        let sum = |f: fn(&Round) -> u64| all.iter().map(|(_, x)| f(x)).sum::<u64>();
        let name = match r.id.as_str() {
            "local.maze" => "高速进弯 / 停滞",
            "local.ink" => "漏球 / 对照",
            _ => "预瞄更准 / 直瞄更准",
        };
        let status = if self.pending(&r.id, actor)?.is_some() {
            "有候选待审，请从服务管理查看"
        } else if on {
            "已开启自动自学，发布仍需审批"
        } else {
            "自主生成已关闭，可手动生成候选"
        };
        let mut status = status.to_owned();
        if matches!(r.id.as_str(), "local.arena" | "local.cube" | "local.paper") {
            let runs:i64=self.db.query_row("SELECT coalesce(sum(runs),0) FROM study_budget WHERE provider=? AND actor=? AND day=unixepoch()/86400",[&r.id,actor],|q|q.get(0))?;
            let (code, policy) = self.versions(&r, actor)?;
            status = format!(
                "运行时 {} · 策略 {policy} · 今日研究 {runs}/3 · {status}",
                &code[..12]
            );
            status += &format!("\n{}", player::status(&self.db, &r, actor)?);
            if let Some((tries,gain,proposed))=self.db.query_row("SELECT tried,gain,proposed FROM research r JOIN builds b ON b.hash=r.hash WHERE b.provider=? AND r.actor=? AND tried>0 ORDER BY r.n DESC LIMIT 1",[&r.id,actor],|q|Ok((q.get::<_,i64>(0)?,q.get::<_,i64>(1)?,q.get::<_,bool>(2)?))).optional()?{
                status+=&format!("\n最近搜索 {tries} 次 · 保留集 {gain:+} · {}",if proposed{"已提交候选"}else{"保留原策略"});
            }
        }
        if r.id == "local.paper" {
            return Ok(format!(
                "纸上弹球 · 近 {} 局 · 最高 {} 分 · 挥板 {} 次 · 丢球 {} 次\n{status}",
                all.len(),
                all.iter().map(|(_, r)| r.score).max().unwrap_or(0),
                sum(|x| x.positive),
                sum(|x| x.damaged)
            ));
        }
        if r.id == "local.cube" {
            return Ok(format!(
                "魔方实验室 · 近 {} 局 · 还原 {} 次 · 超出深度 {} 次\n{status}",
                all.len(),
                sum(|x| x.positive),
                sum(|x| x.negative)
            ));
        }
        if r.id == "local.arena" {
            return Ok(format!(
                "前线训练场 · 近 {} 局 · 最高 {} 分\n自动受击 {} 次\n{status}",
                all.len(),
                all.iter().map(|(_, x)| x.score).max().unwrap_or(0),
                sum(|x| x.damaged)
            ));
        }
        if r.id == "local.fruit" {
            return Ok(format!(
                "水果忍者 · 近 {} 局 · 最高 {} 分\n多目标机会 {} · 自动误碰 {} · {}型\n{}",
                all.len(),
                all.iter().map(|(_, x)| x.score).max().unwrap_or(0),
                sum(|x| x.positive),
                sum(|x| x.damaged),
                academy::label(academy::preferred(&self.db, &r.hash, actor)?),
                status
            ));
        }
        if r.id == "local.race" {
            return Ok(format!(
                "极速新星 · 近 {} 局 · 最远 {}\n撞墙 {} 次 · 大幅偏离 {} 步 · 限速 {} 步\n{}",
                all.len(),
                all.iter().map(|(_, x)| x.score).max().unwrap_or(0),
                sum(|x| x.damaged),
                sum(|x| x.wide),
                sum(|x| x.limited),
                status
            ));
        }
        Ok(format!(
            "{} · 近 {} 局 · 最高 {}\n{}　{} / {}\n受击 {} · 激光命中 {} · 击破首领 {}\n{}",
            r.catalog.games[0].name,
            all.len(),
            all.iter().map(|(_, x)| x.score).max().unwrap_or(0),
            name,
            sum(|x| x.positive),
            sum(|x| x.negative),
            sum(|x| x.damaged),
            sum(|x| x.laser),
            sum(|x| x.cleared),
            status
        ))
    }
}

impl Session {
    pub(super) fn finish_play(&mut self) -> Result<()> {
        let Some(sample) = self.practice.as_ref() else {
            return Ok(());
        };
        let r = &self.route;
        let a = &self.actor;
        let tx = self
            .store
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        valid_route(&tx, r)?;
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM saved_play WHERE session=?)",
            [&self.session_key],
            |q| q.get::<_, bool>(0),
        )? {
            self.practice = None;
            return Ok(());
        }
        let clean = match r.id.as_str() {
            "local.maze" | "local.ink" => sample.positive == 0,
            "local.cube" => sample.negative == 0,
            _ => sample.damaged == 0,
        };
        if library::supported(&r.id) {
            let (expected, slot) = research::plan(&tx, &r.hash, a)?;
            // One assignment per game process. A concurrent game or an in-window restart
            // cannot fill the following slot with the previously loaded program.
            // A normal review can summarize a partial puzzle. A paired score must cover
            // all three challenges, otherwise an early close could cause a false rollback.
            let incomplete = slot.is_some() && !sample.comparable(&r.id);
            if self.trial != slot || self.strategy != expected || incomplete {
                self.practice = None;
                return Ok(());
            }
            let added = player::record(
                &tx,
                r,
                a,
                &self.session_key,
                &self.strategy,
                sample.score,
                clean,
            )?;
            if added && let Some(p) = &sample.participation {
                p.save(&tx, &self.session_key, sample.frames)?;
            }
            if added && slot.is_some() {
                research::finish(&tx, r, a, &self.session_key, sample.frames)?;
            }
            if !added || slot.is_some() || self.strategy != r.hash {
                tx.commit()?;
                self.practice = None;
                return Ok(());
            }
        }
        tx.execute(
            "INSERT INTO practice(hash,actor,origin,data) VALUES(?,?,?,?)",
            params![r.hash, a, r.hash, serde_json::to_string(&sample)?],
        )?;
        tx.execute(
            "INSERT INTO saved_play(session,n) VALUES(?,?)",
            params![self.session_key, tx.last_insert_rowid()],
        )?;
        tx.execute("DELETE FROM practice WHERE hash=?1 AND actor=?2 AND n NOT IN (SELECT n FROM practice WHERE hash=?1 AND actor=?2 ORDER BY n DESC LIMIT 12)",params![r.hash,a])?;
        growth::play(&tx, &r.hash, a, sample.score, clean)?;
        // Queue the new evidence atomically. A crash after commit must not lose the study.
        let scheduled = matches!(r.id.as_str(), "local.arena" | "local.cube" | "local.paper");
        let recheck = scheduled && research::drift(&tx, r, a)?;
        if recheck {
            player::changed(&tx, r, a)?;
        }
        let ready = if !recheck
            && enabled(&tx, &r.id, a)?
            && !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM observations WHERE hash=? AND actor=?)",
                [&r.hash, a],
                |r| r.get::<_, bool>(0),
            )?
            && let Ok(evidence) = lesson(&tx, &r.hash, a)
        {
            if scheduled {
                training::enqueue(&tx, &r.hash, a, &evidence.revision)?;
            }
            true
        } else {
            false
        };
        tx.commit()?;
        self.practice = None;
        if !ready || self.store.pending(&r.id, a)?.is_some() {
            return Ok(());
        }
        let (path, id, actor) = (self.store.base.clone(), r.id.clone(), a.clone());
        let kits = std::env::current_exe()?.with_file_name("game-kits");
        #[cfg(test)]
        let kits = if kits.is_dir() {
            kits
        } else {
            PathBuf::from("dist/game-kits")
        };
        std::thread::Builder::new()
            .name("local-practice".into())
            .spawn(move || {
                if let Ok(mut s) = Store::at(path) {
                    let outcome =
                        if matches!(id.as_str(), "local.arena" | "local.cube" | "local.paper") {
                            training::train(&mut s, &actor, &kits)
                        } else {
                            s.auto_propose(&kits, &id, &actor, None).map(|_| ())
                        };
                    if let Err(err) = outcome {
                        let _ = s.record(Some(&actor), &id, "", "离线自学未提交", &err.to_string());
                    }
                }
            })?;
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        for _ in 0..3 {
            if self.practice.is_none() {
                break;
            }
            match self.finish_play() {
                Ok(()) => break,
                Err(e)
                    if matches!(
                        e.downcast_ref::<rusqlite::Error>()
                            .and_then(|x| x.sqlite_error_code()),
                        Some(
                            rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                        )
                    ) =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(50))
                }
                Err(_) => break,
            }
        }
        if self.practice.is_some() {
            let _ = self.store.record(
                Some(&self.actor),
                &self.route.id,
                &self.route.hash,
                "复盘未保存",
                "数据库繁忙或对局版本已失效",
            );
        }
    }
}
pub(super) fn check_auto(s: &Store, id: &str, actor: &str) -> Result<()> {
    ensure!(
        enabled(&s.db, id, actor)? && s.pending(id, actor)?.is_none(),
        "已关闭或有待审候选"
    );
    Ok(())
}

// A timing preference is only a hypothesis when switching domains. Compare it with
// a safety-only start, retain both measurements, and never export observations.
pub(super) fn bootstrap(
    db: &Connection,
    actor: &str,
    id: &str,
    data: &Curriculum,
    base: &Program,
) -> Result<Option<(Score, Value, String)>> {
    let mut query=db.prepare("SELECT b.provider,s.weight,t.skill,t.weight FROM learned_skills s
        JOIN builds b ON b.hash=s.hash JOIN providers p ON p.current=b.hash
        LEFT JOIN learned_skills t ON t.hash=s.hash AND t.actor=s.actor AND t.skill IN ('lead','early_flip','early_brake')
        WHERE s.actor=? AND s.skill='safe_pass' AND b.provider<>? AND b.bad=0
        ORDER BY b.provider")?;
    let donors = query.query_map([actor, id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i16>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<i16>>(3)?,
        ))
    })?;
    let mut best: Option<(Score, Value, String)> = None;
    let mut attempts = Vec::new();
    for donor in donors {
        let (provider, safety, skill, timing) = donor?;
        for combined in [false, true] {
            let mut features = vec!["safe_pass".to_owned()];
            let mut weights = vec![safety];
            if combined {
                let Some(weight) = timing else { continue };
                features.push(data.features[1].clone());
                weights.push(weight);
            }
            let (score, proof) = data.transfer(base, &features, &Program { weights })?;
            attempts.push(
                json!({"from":provider,"timing_source":if combined{skill.as_deref()}else{None},
                "features":features,"seed":proof["seed"],"initial":proof["zero_hold"],
                "tried":proof["warm"]["tried"],"accepted":proof["accepted"]}),
            );
            let label = if combined {
                "安全与提前量"
            } else {
                "安全技能"
            };
            if best.as_ref().is_none_or(|(current, _, _)| {
                score.held_after >= current.held_after
                    && (score.after, std::cmp::Reverse(score.tried))
                        > (current.after, std::cmp::Reverse(current.tried))
            }) {
                best = Some((score, proof, format!("{provider} · 当前角色{label}")));
            }
        }
    }
    if let Some((_, proof, _)) = &mut best {
        proof["attempts"] = json!(attempts)
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn round(pos: u64, neg: u64) -> Value {
        json!({"score":140,"auto":360,"details":{"wins":pos,"losses":neg},
            "feedback":{"key":"frame","actions":[[0,0,2],[32,2,1],[32,8,0]],"reward":[0,32,32]}})
    }
    #[test]
    fn crossover_needs_the_whole_cube_series() {
        for (wins, losses, valid) in [
            (0, 1, false),
            (2, 0, false),
            (1, 2, true),
            (3, 0, true),
            (4, 0, false),
        ] {
            let sample = Round::parse(&round(wins, losses)).unwrap();
            assert_eq!(sample.comparable("local.cube"), valid);
            assert!(sample.comparable("local.paper"));
        }
    }
    #[test]
    fn invalid_and_short_sessions_are_ignored() {
        let mut val = round(5, 0);
        assert!(Round::parse(&val).is_some());
        val["auto"] = json!(239);
        assert!(Round::parse(&val).is_none());
        val["auto"] = json!(360);
        val["feedback"]["actions"][2][1] = json!(32767);
        assert!(Round::parse(&val).is_none());
    }
    #[test]
    fn versioned_evidence_and_forgetting() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE builds(hash TEXT PRIMARY KEY,provider TEXT); CREATE TABLE providers(id TEXT PRIMARY KEY);INSERT INTO providers VALUES('local.strike'); INSERT INTO builds VALUES('a','local.strike'),('b','local.strike')")?;
        init(&db)?;
        let save = |actor: &str, pos, neg| -> Result<()> {
            let row = Round::parse(&round(pos, neg)).unwrap();
            db.execute(
                "INSERT INTO practice(hash,actor,origin,data) VALUES('a',?,'a',?)",
                params![actor, serde_json::to_string(&row)?],
            )?;
            Ok(())
        };
        save("whale", 1, 4)?;
        save("maple", 7, 1)?;
        assert!(lesson(&db, "a", "whale").is_err());
        save("whale", 4, 1)?;
        assert!(lesson(&db, "a", "whale").is_err());
        save("whale", 1, 6)?;
        let first = lesson(&db, "a", "whale")?;
        assert!(first.reverse);
        save("whale", 9, 0)?;
        assert_ne!(current_revision(&db, "a", "whale")?, Some(first.revision));
        migrate(&db, "b", Some("a"))?;
        assert!(lesson(&db, "b", "whale").is_err());
        assert_eq!(rounds(&db, "b", "whale", true)?.len(), 4);
        forget(&db, "local.strike", "whale")?;
        assert!(rounds(&db, "a", "whale", true)?.is_empty());
        assert!(rounds(&db, "b", "whale", true)?.is_empty());
        assert_eq!(rounds(&db, "b", "maple", true)?.len(), 1);
        db.execute("DELETE FROM builds", [])?;
        assert!(rounds(&db, "b", "maple", true)?.is_empty());
        Ok(())
    }
}
