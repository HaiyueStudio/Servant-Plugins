//! Numeric participation and preferences. Never treat missing telemetry as inactivity.
use super::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Participation {
    human: u32,
    shared: u32,
    commands: u32,
    actions: u32,
}
pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS participation(
        n INTEGER PRIMARY KEY REFERENCES player_round ON DELETE CASCADE,
        human INTEGER,auto INTEGER,shared INTEGER,commands INTEGER,actions INTEGER);
        CREATE TABLE IF NOT EXISTS dialogue(
        provider TEXT REFERENCES providers ON DELETE CASCADE,actor TEXT,mode INTEGER DEFAULT 0,
        muted INTEGER DEFAULT 0,asked INTEGER DEFAULT 0,last INTEGER DEFAULT 0,
        PRIMARY KEY(provider,actor));",
    )?;
    Ok(())
}
impl Participation {
    pub fn save(&self, db: &Connection, key: &str, auto: i64) -> Result<()> {
        if auto > 0
            && [self.human, self.shared, self.commands, self.actions]
                .into_iter()
                .all(|n| n <= 1_000_000)
        {
            db.execute(
                "INSERT INTO participation SELECT n,?,?,?,?,? FROM player_round WHERE session=?",
                params![
                    self.human,
                    auto,
                    self.shared,
                    self.commands,
                    self.actions,
                    key
                ],
            )?;
        }
        Ok(())
    }
}
#[derive(Default, Debug, Serialize)]
pub(super) struct Axes {
    pub n: i64,
    pub involvement: i64,
    pub pace: i64,
    pub coordination: i64,
    pub safe: i64,
    pub preference: i64,
    pub muted: bool,
}
pub(super) fn axes(db: &Connection, id: &str, a: &str) -> Result<Axes> {
    let mut x = Axes::default();
    (x.preference, x.muted) = db
        .query_row(
            "SELECT mode,muted FROM dialogue WHERE provider=? AND actor=?",
            [id, a],
            |q| Ok((q.get(0)?, q.get(1)?)),
        )
        .optional()?
        .unwrap_or_default();
    let mut q=db.prepare("SELECT human,auto,shared,commands,actions,clean FROM player_round JOIN participation USING(n)
        WHERE provider=? AND actor=? ORDER BY n DESC LIMIT 24")?;
    let mut rows = q.query([id, a])?;
    let mut total = 0;
    while let Some(row) = rows.next()? {
        let [human, auto, shared, commands, actions, clean]: [i64; 6] = [
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
        ];
        let weight = 6 - x.n / 4;
        x.n += 1;
        total += weight;
        // A manual cube turn is not a frame of real-time movement. Use session participation.
        x.involvement += weight
            * if id == "local.cube" {
                i64::from(human > 0) * 100
            } else {
                100 * human / (human + auto)
            };
        x.pace += weight * 1000 * actions / auto;
        x.coordination += weight * i64::from(shared > 0 || commands > 0) * 100;
        x.safe += weight * 100 * clean;
    }
    for k in [
        &mut x.involvement,
        &mut x.pace,
        &mut x.coordination,
        &mut x.safe,
    ] {
        *k /= total.max(1);
    }
    Ok(x)
}
impl Axes {
    pub fn label(&self, id: &str) -> String {
        let mode = match self.preference {
            2 => "稳健",
            3 => "迅捷",
            _ => "自适应",
        };
        if self.n == 0 {
            return format!("暂无参与记录 · {mode}");
        }
        let unit = if id == "local.cube" {
            "参与局"
        } else {
            "参与帧"
        };
        let team = if id == "local.arena" {
            format!(" · 协同 {}%", self.coordination)
        } else {
            String::new()
        };
        format!(
            "{} 局 · {unit} {}% · 千帧动作 {} · 安全 {}%{team} · {mode}",
            self.n, self.involvement, self.pace, self.safe
        )
    }
    fn recipe(&self, id: &str, base: i64, epoch: i64) -> (i64, i64) {
        let mode = if self.preference != 0 {
            self.preference
        } else if self.n < 2 || base != 1 {
            base
        } else if self.safe < 50 || self.involvement >= 25 && id != "local.cube" {
            2
        } else if self.coordination >= 50 || self.pace > 35 {
            3
        } else {
            1
        };
        let index = match mode {
            2 => 0,
            3 => 2,
            _ => 1,
        };
        let parameter = match id {
            "local.paper" => 2 * (1 + ((index * 2 + i64::from(self.pace >= 5) + epoch) % 6)),
            "local.cube" => [1, 2, 3, 5, 6, 7, 9, 10, 11]
                [((index * 3 + i64::from(self.involvement >= 50) + epoch) % 9) as usize],
            _ => 0,
        };
        (mode, parameter)
    }
}
pub(super) fn personalize(
    db: &Connection,
    id: &str,
    h: &str,
    a: &str,
    ctx: &mut Value,
) -> Result<()> {
    let mut x = axes(db, id, a)?;
    let signal = &mut ctx["signal"]["weights"];
    let base = signal[2].as_i64().context("训练风格")?;
    let epoch = signal[0].as_i64().context("研究轮次")? / 2;
    // Only borrow a weak prior during cold start, never raw cross-game frame rates.
    if x.preference == 0 && x.n < 4 && base == 1 {
        let prior = research::profile(db, a)?;
        if prior.games >= 2 {
            x.preference = if prior.safety >= 60 {
                2
            } else if prior.safety <= 40 && x.safe >= 75 {
                3
            } else {
                0
            };
        }
    }
    // Explicit course selection and the injury guard take precedence over automatic estimates.
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM trajectory WHERE hash=?1 AND actor=?2 AND cautious)
        OR EXISTS(SELECT 1 FROM course_pref WHERE hash=?1 AND actor=?2 AND style BETWEEN 1 AND 3)",
        [h, a],
        |q| q.get::<_, bool>(0),
    )? {
        x.preference = base;
    }
    let (mode, param) = x.recipe(id, base, epoch);
    signal[2] = json!(mode);
    if id != "local.arena" {
        signal[1] = json!(param)
    }
    if let Some(next) = alternative(db, h, id, a, ctx)? {
        *ctx = next
    }
    Ok(())
}

// Explore a finite neighbourhood after a measured refusal. No held-out scores enter
// the generator. Deduplicate against the exact context, including the incumbent.
pub(super) fn alternative(
    db: &Connection,
    h: &str,
    id: &str,
    a: &str,
    current: &Value,
) -> Result<Option<Value>> {
    if !racing::already_failed(db, h, a, current)? {
        return Ok(None);
    }
    let mut variants = vec![];
    let key = current["signal"]["weights"][1]
        .as_i64()
        .context("训练参数")?;
    match id {
        "local.paper" | "local.cube" => {
            // A failed expansion gets a control probe without the extra operator.
            // The same safety suite and approval path still apply.
            let mut control = current.clone();
            control["signal"]["weights"][1] = json!(0);
            variants.push(control);
            let allowed: &[i64] = if id == "local.paper" {
                &[2, 4, 6, 8, 10, 12]
            } else {
                &[1, 2, 3, 5, 6, 7, 9, 10, 11]
            };
            let mut order = allowed.to_vec();
            order.sort_by_key(|k| k.abs_diff(key));
            for k in order {
                let mut v = current.clone();
                v["signal"]["weights"][1] = json!(k);
                variants.push(v);
            }
        }
        "local.arena" => {
            let mut local = current.clone();
            let obj = local.as_object_mut().context("个人模型")?;
            obj.remove("donor");
            obj.remove("skill");
            local["signal"]["weights"][1] = json!(0);
            variants.push(local.clone());
            let mut seen = std::collections::BTreeSet::new();
            for prior in training::donors(db, a)? {
                let k = prior["weight"].as_i64().context("来源技能")?;
                if !seen.insert(k) {
                    continue;
                }
                let mut v = local.clone();
                v["donor"] = prior["hash"].clone();
                v["skill"] = prior["skill"].clone();
                v["signal"]["weights"][1] = json!(k);
                variants.push(v);
            }
        }
        _ => return Ok(None),
    }
    for v in variants {
        if !racing::already_failed(db, h, a, &v)? {
            return Ok(Some(v));
        }
    }
    Ok(None)
}
pub(super) fn continue_search(
    db: &Connection,
    h: &str,
    id: &str,
    a: &str,
    ctx: &Value,
) -> Result<()> {
    let Some(v) = alternative(db, h, id, a, ctx)? else {
        return Ok(());
    };
    let epoch = ctx["signal"]["weights"][0].as_i64().context("实验课程")? / 2;
    let control = matches!(id, "local.paper" | "local.cube") && v["signal"]["weights"][1] == 0;
    if control || epoch == 2 {
        let delay = if control && epoch < 2 { 120 } else { 1800 };
        ensure!(
            db.execute(
                "UPDATE study SET epoch=?,due=unixepoch()+? WHERE hash=? AND actor=? AND lease=0",
                params![epoch, delay, h, a]
            )? == 1
        );
    }
    Ok(())
}
impl Store {
    pub fn play_preference(&mut self, a: &str, mode: i64) -> Result<String> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let r = route(&tx)?.context("请选择游戏")?;
        ensure!(library::supported(&r.id));
        let label = match mode {
            -2 => "已关闭主动询问",
            -1 => "已恢复主动询问",
            0 => "恢复自适应",
            2 => "优先稳健",
            3 => "优先迅捷",
            _ => bail!("未知偏好"),
        };
        tx.execute(
            "INSERT OR IGNORE INTO dialogue(provider,actor) VALUES(?,?)",
            [&r.id, a],
        )?;
        if mode < 0 {
            tx.execute(
                "UPDATE dialogue SET muted=? WHERE provider=? AND actor=?",
                params![mode == -2, r.id, a],
            )?;
        } else {
            research::available(&tx, &r.id, a)?;
            if tx.execute("UPDATE dialogue SET mode=?,asked=unixepoch() WHERE provider=? AND actor=? AND mode<>?",params![mode,r.id,a,mode])?>0{
                player::changed(&tx,&r,a)?;
            }
        }
        tx.commit()?;
        Ok(format!(
            "{} · {label}。偏好用于后续研究，当前算法不变。",
            r.id
        ))
    }
}
pub(super) fn ask(db: &mut Connection, a: &str) -> Result<Option<&'static str>> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let Some(r) = route(&tx)? else {
        return Ok(None);
    };
    if !library::supported(&r.id) || research::running(&tx, &r.hash, a)? {
        return Ok(None);
    }
    let row=tx.query_row("SELECT n,rating,clean,human,shared FROM player_round JOIN participation USING(n) WHERE hash=? AND actor=? AND stamp>unixepoch()-600 ORDER BY n DESC LIMIT 1",
       [&r.hash,a],|q|Ok((q.get::<_,i64>(0)?,q.get::<_,i64>(1)?,q.get::<_,bool>(2)?,q.get::<_,i64>(3)?,q.get::<_,i64>(4)?))).optional()?;
    let Some((n, rating, clean, human, shared)) = row else {
        return Ok(None);
    };
    let x = axes(&tx, &r.id, a)?;
    if x.muted
        || x.preference != 0
        || x.n < 2
        || !matches!(rating, 0 | 2)
        || research::available(&tx, &r.id, a).is_err()
    {
        return Ok(None);
    }
    let text = match (r.id.as_str(), rating == 2 || !clean) {
        ("local.arena", true) => "下一轮要我优先保护血量吗？回复「陪玩偏好 稳健」。",
        ("local.paper", true) => "想让我换个更稳的接球时机吗？回复「陪玩偏好 稳健」。",
        ("local.cube", true) => "要试试另一种还原顺序吗？回复「陪玩偏好 稳健」。",
        (_, false) if human == 0 => return Ok(None),
        ("local.arena", false) if shared > 0 => {
            "刚才你走位、我掩护。想试试更快出手吗？回复「陪玩偏好 迅捷」。"
        }
        ("local.cube", false) => {
            "我们一起转过魔方了。要换个搜索顺序试试吗？回复「陪玩偏好 迅捷」。"
        }
        ("local.paper", false) => "刚才我们轮流接球。想让我早点预判吗？回复「陪玩偏好 迅捷」。",
        _ => "想试试更快的配合吗？回复「陪玩偏好 迅捷」。",
    };
    if tx.execute("INSERT INTO dialogue(provider,actor,asked,last) VALUES(?,?,unixepoch(),?)
       ON CONFLICT(provider,actor) DO UPDATE SET asked=unixepoch(),last=excluded.last WHERE asked<=unixepoch()-1800 AND last<excluded.last",params![r.id,a,n])?==0{return Ok(None)}
    tx.commit()?;
    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn personal_search_tracks_evidence_and_manual_priority() {
        let mut x = Axes {
            n: 3,
            safe: 100,
            involvement: 4,
            coordination: 80,
            ..Default::default()
        };
        assert_eq!(x.recipe("local.arena", 1, 0).0, 3);
        x.involvement = 60;
        assert_eq!(x.recipe("local.arena", 1, 0).0, 2);
        for id in ["local.paper", "local.cube"] {
            x.preference = 2;
            let a = x.recipe(id, 1, 0);
            x.preference = 3;
            let b = x.recipe(id, 1, 0);
            assert_ne!(a.1, b.1);
            for k in 0..3 {
                let p = x.recipe(id, 1, k).1;
                if id == "local.paper" {
                    assert!(p % 2 == 0 && (2..=12).contains(&p))
                } else {
                    assert!(p % 4 != 0 && (1..=11).contains(&p))
                }
            }
        }
    }
    #[test]
    fn measured_failure_changes_search_and_exhaustion_stops() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("pet-search-{}", token()?));
        let s = Store::at(dir.clone())?;
        let db = &s.db;
        db.execute_batch(
            "INSERT INTO builds(hash,provider,version) VALUES('b','local.paper','1.0.0');
            INSERT INTO providers VALUES('local.paper','b',NULL);
            INSERT INTO study(hash,actor,epoch) VALUES('b','whale',2);",
        )?;
        // Reproduce the real pinball refusal. Settlement has tentatively
        // advanced to the next stage. Restore the original stage exactly once.
        let failed = json!({"signal":{"weights":[1,10,3]}});
        db.execute("UPDATE study SET epoch=1", [])?;
        db.execute(
            "INSERT INTO failed_probe VALUES('b','whale',?)",
            [failed.to_string()],
        )?;
        continue_search(db, "b", "local.paper", "whale", &failed)?;
        assert!(db.query_row(
            "SELECT epoch=0 AND due-unixepoch() BETWEEN 115 AND 120 FROM study",
            [],
            |r| r.get::<_, bool>(0)
        )?);
        let baseline = alternative(db, "b", "local.paper", "whale", &failed)?.unwrap();
        assert_eq!(baseline["signal"]["weights"], json!([1, 0, 3]));
        db.execute(
            "INSERT INTO failed_probe VALUES('b','whale',?)",
            [baseline.to_string()],
        )?;
        db.execute("UPDATE study SET epoch=1", [])?;
        continue_search(db, "b", "local.paper", "whale", &baseline)?;
        assert_eq!(
            db.query_row("SELECT epoch FROM study", [], |r| r.get::<_, i64>(0))?,
            1
        );
        db.execute("UPDATE study SET epoch=2", [])?;
        let mut ctx = json!({"signal":{"weights":[4,6,2]}});
        let mut seen = std::collections::BTreeSet::new();
        for i in 1..=7 {
            assert!(seen.insert(ctx.to_string()));
            db.execute(
                "INSERT INTO failed_probe VALUES('b','whale',?)",
                [ctx.to_string()],
            )?;
            db.execute("UPDATE study SET due=0", [])?;
            continue_search(db, "b", "local.paper", "whale", &ctx)?;
            let due = db.query_row("SELECT due FROM study", [], |q| q.get::<_, i64>(0))?;
            assert_eq!(due > 0, i < 7);
            assert!(alternative(db, "b", "local.paper", "whale/p", &ctx)?.is_none());
            let next = alternative(db, "b", "local.paper", "whale", &ctx)?;
            assert_eq!(next.is_some(), i < 7);
            if let Some(v) = next {
                if i == 1 {
                    assert_eq!(v["signal"]["weights"][1], 0);
                }
                ctx = v;
            }
        }
        drop(s);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn prompts_have_expiry_cooldown_and_owner_scope() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("pet-prompt-{}", token()?));
        let mut s = Store::at(dir.clone())?;
        let c = json!({"games":[{"id":"g","name":"one","aliases":[],"adaptive":false,"modes":false,"tactical":false,"controls":""}],"help":""});
        s.db.execute("INSERT INTO builds(hash,provider,version,policy,catalog) VALUES('h','local.paper','1.0.0',0,?)",[c.to_string()])?;
        s.db.execute_batch("INSERT INTO providers VALUES('local.paper','h',NULL);UPDATE routing SET selected='local.paper';")?;
        let r = s.selected()?.unwrap();
        let a = "whale/project";
        let p = Participation {
            human: 60,
            shared: 0,
            commands: 0,
            actions: 4,
        };
        for key in ["a", "b", "c"] {
            player::record(&s.db, &r, a, key, "h", 12, false)?;
            if key != "a" {
                p.save(&s.db, key, 540)?;
            }
        }
        assert_eq!(axes(&s.db, &r.id, a)?.involvement, 10);
        assert_eq!(axes(&s.db, &r.id, a)?.n, 2);
        assert!(ask(&mut s.db, "whale")?.is_none());
        s.play_preference(a, -2)?;
        assert!(ask(&mut s.db, a)?.is_none());
        s.play_preference(a, -1)?;
        assert!(ask(&mut s.db, a)?.unwrap().contains("稳健"));
        assert!(ask(&mut s.db, a)?.is_none());
        player::record(&s.db, &r, a, "d", "h", 10, false)?;
        p.save(&s.db, "d", 540)?;
        assert!(ask(&mut s.db, a)?.is_none());
        s.db.execute("UPDATE dialogue SET asked=0", [])?;
        s.db.execute("UPDATE player_round SET stamp=0", [])?;
        assert!(ask(&mut s.db, a)?.is_none());
        s.play_preference(a, 3)?;
        assert_eq!(axes(&s.db, &r.id, a)?.preference, 3);
        player::forget(&s.db, &r.id, a)?;
        assert_eq!(axes(&s.db, &r.id, a)?.preference, 0);
        assert_eq!(
            s.db.query_row("SELECT count(*) FROM participation", [], |q| q
                .get::<_, i64>(0))?,
            0
        );
        drop(s);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
