//! Fixed-size snapshots learned by the active game's local controller.
//! Saving the same snapshot twice must not train twice. No positions or event log.
use crate::{
    arcade::{Game, INK, PATH, TANK},
    memory::Memory,
};
use anyhow::{Result, ensure};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub n: u32,
    pub fast: i16,
    pub slow: i16,
    pub ms: u16,
    pub recent: u16,
    pub lanes: [u16; 3],
    pub routes: [u16; 9],
    pub chains: [u16; 9],
    #[serde(default)]
    pub credit: u8,
    pub results: [u16; 8],
    #[serde(default)]
    pub values: [i16; 16],
}
impl Profile {
    pub fn valid(&self) -> bool {
        self.values.iter().enumerate().all(|(i, n)| {
            if i % 4 == 0 {
                (0..=10000).contains(n)
            } else {
                (-1000..=1000).contains(n)
            }
        }) && self.credit <= 1
            && self.n <= 1_000_000
            && (-100..=100).contains(&self.fast)
            && (-100..=100).contains(&self.slow)
            && self.ms <= 3000
            && self.recent <= 3000
            && self
                .lanes
                .iter()
                .chain(&self.routes)
                .chain(&self.chains)
                .chain(&self.results)
                .all(|v| *v <= 1000)
    }
    pub fn bias(&self) -> i16 {
        let weight = if (self.fast - self.slow).abs() > 35 {
            90
        } else {
            56
        };
        ((i32::from(self.fast) * weight + i32::from(self.slow) * (100 - weight)) as f32 / 100.)
            .round() as i16
    }
    // Numeric fields only, sent to local embedded games. No user identifier.
    pub fn wire(&self) -> String {
        let mut tokens = vec![
            self.n.to_string(),
            self.fast.to_string(),
            self.slow.to_string(),
            self.ms.to_string(),
            self.recent.to_string(),
        ];
        tokens.extend(
            self.lanes
                .iter()
                .chain(&self.routes)
                .chain(&self.chains)
                .chain(&self.results)
                .map(u16::to_string),
        );
        if self.values.iter().any(|n| *n != 0) {
            tokens.extend(self.values.iter().map(i16::to_string));
        }
        tokens.join(",")
    }
    pub fn summary(&self, g: Game) -> String {
        let mut s = String::new();
        if (self.fast - self.slow).abs() > 35 {
            s.push_str(if self.fast > self.slow {
                "近期比以往更积极。"
            } else {
                "近期比以往更谨慎。"
            });
        }
        let updates: i32 = self
            .values
            .as_chunks::<4>()
            .0
            .iter()
            .map(|v| i32::from(v[0]))
            .sum();
        if updates > 0 {
            s.push_str(&format!("已积累 {updates} 次分目标战术更新。"));
        }
        if !matches!(g, TANK | INK | PATH) {
            return s;
        }
        let zones = ["左侧", "中路", "右侧"];
        let verbs = match g {
            TANK => ["推进", "横移或后撤", "开火"],
            INK => ["横走", "纵走", "转弯"],
            _ => ["直放", "旋转", "换牌"],
        };
        let strongest = |values: &[u16]| {
            values
                .iter()
                .enumerate()
                .max_by_key(|(_, v)| **v)
                .filter(|(_, v)| **v >= 150)
                .map(|(i, _)| i)
        };
        if let Some(k) = strongest(&self.routes) {
            s.push_str(&format!("常从{}转向{}。", zones[k / 3], zones[k % 3]));
        } else if let Some(k) = strongest(&self.lanes).filter(|i| self.lanes[*i] >= 500) {
            s.push_str(&format!("常走{}。", zones[k]));
        }
        if let Some(k) = strongest(&self.chains) {
            if k / 3 == k % 3 {
                s.push_str(&format!("常连续{}。", verbs[k / 3]));
            } else {
                s.push_str(&format!("常在{}后{}。", verbs[k / 3], verbs[k % 3]));
            }
        }
        if self.recent > 0 {
            s.push_str(&format!(
                "{}近期约 {} 毫秒，长期约 {} 毫秒。",
                if g == INK {
                    "落笔间隔"
                } else {
                    "换动作间隔"
                },
                self.recent,
                self.ms
            ));
        }
        s
    }
}
impl Memory {
    pub fn team_profile(&self, g: Game) -> Result<Option<Profile>> {
        let row: Option<String> = self
            .db
            .query_row(
                "SELECT data FROM play_team WHERE scope=?1 AND game=?2",
                params![self.scope, g.id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(row
            .as_deref()
            .and_then(|s| serde_json::from_str::<Profile>(s).ok())
            .filter(|p| p.n >= 6 && p.valid())
            .map(|mut p| {
                // Pre-0.23 tank scores included human-only kills. Keep habits,
                // discard only those scores before starting a paired learner.
                if g == TANK && p.credit == 0 {
                    p.results = [0; 8];
                }
                p
            }))
    }
    pub fn team_wire(&self, g: Game) -> Result<Option<String>> {
        if !self.learns_play()? {
            return Ok(None);
        }
        Ok(self.team_profile(g)?.map(|p| p.wire()))
    }
    pub fn update_profile(&self, g: Game, profile: Option<&Profile>, bias: i16) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        if !self.learns_play()? {
            return Ok(());
        }
        if let Some(p) = profile {
            ensure!(p.valid() && p.n >= 6, "无效的陪玩统计");
            tx.execute("INSERT INTO play_team(scope,game,data) VALUES(?1,?2,?3)
                 ON CONFLICT(scope,game) DO UPDATE SET data=excluded.data WHERE data<>excluded.data",
                params![self.scope,g.id,serde_json::to_string(p)?])?;
        }
        tx.execute(
            "INSERT INTO play_bias(scope,game,bias) VALUES(?1,?2,?3)
            ON CONFLICT(scope,game) DO UPDATE SET bias=excluded.bias WHERE bias<>excluded.bias",
            params![self.scope, g.id, profile.map_or(bias, Profile::bias)],
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhythm::Rhythm;
    #[test]
    fn snapshots_are_bounded_isolated_idempotent_and_erasable() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "pet-team-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut model = Profile {
            n: 40,
            fast: 80,
            slow: -45,
            ms: 680,
            recent: 275,
            ..Default::default()
        };
        model.routes[2] = 432;
        model.chains[2] = 354;
        let mut sample = Rhythm {
            count: 18,
            bias: 81,
            locked: false,
            profile: Some(model.clone()),
        };
        {
            let db = Memory::open(&dir, "qa/A")?;
            db.remember_play(TANK, &sample)?;
            assert_eq!(db.team_profile(TANK)?, None);
            db.play_command("开启陪玩学习")?;
            let mut legacy = model.clone();
            legacy.results = [199; 8];
            db.update_profile(TANK, Some(&legacy), 20)?;
            assert_eq!(db.team_profile(TANK)?, Some(model.clone()));
            legacy.credit = 1;
            legacy.values[0] = 10;
            legacy.values[1] = -345;
            assert_eq!(legacy.wire().split(',').count(), 50);
            legacy.values[2] = 1001;
            assert!(!legacy.valid());
            legacy.values[2] = 1000;
            db.update_profile(TANK, Some(&legacy), 20)?;
            assert_eq!(db.team_profile(TANK)?, Some(legacy));
            db.remember_play(TANK, &sample)?;
            db.remember_play(TANK, &sample)?;
            assert_eq!(db.team_wire(TANK)?.unwrap().split(',').count(), 34);
            assert!(db.play_summary()?.unwrap().contains("推进后开火"));
        }
        {
            let mut db = Memory::open(&dir, "qa/A")?;
            assert_eq!(db.team_profile(TANK)?, Some(model.clone()));
            assert_eq!(db.team_profile(INK)?, None);
            assert_eq!(Memory::open(&dir, "qa/B")?.team_profile(TANK)?, None);
            assert_eq!(db.opening(TANK)?, "press");
            let mut changed = model.clone();
            changed.n = 60;
            changed.fast = -90;
            changed.slow = 30;
            sample.profile = Some(changed.clone());
            sample.locked = true;
            db.remember_play(TANK, &sample)?;
            assert_eq!(db.team_profile(TANK)?, Some(model.clone()));
            sample.locked = false;
            sample.profile.as_mut().unwrap().results[0] = 1001;
            assert!(!sample.valid());
            db.remember_play(TANK, &sample)?;
            assert_eq!(db.team_profile(TANK)?, Some(model.clone()));
            sample.profile = Some(changed);
            db.play_command("关闭陪玩学习")?;
            db.remember_play(TANK, &sample)?;
            assert_eq!(db.team_wire(TANK)?, None);
            assert_eq!(db.team_profile(TANK)?, Some(model));
            db.play_command("开启陪玩学习")?;
            db.remember_play(TANK, &sample)?;
            assert_eq!(db.opening(TANK)?, "guard");
            db.play_command("忘记陪玩习惯")?;
            assert_eq!(db.team_profile(TANK)?, None);
            db.play_command("开启陪玩学习")?;
            db.remember_play(TANK, &sample)?;
            db.clear()?;
            assert_eq!(db.team_profile(TANK)?, None);
        }
        std::fs::remove_file(dir)?;
        Ok(())
    }
}
