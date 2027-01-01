//! Local aggregate import, independent consent for each Pet role/project.
//! There is exactly one replaceable snapshot per scope; no raw events or scene history.
use crate::{memory::Memory, sense::Scene};
use anyhow::{Context, Result, ensure};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use std::{
    io::Read,
    path::{Path, PathBuf},
};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS battle_profile(
  scope TEXT PRIMARY KEY,sync INTEGER NOT NULL,data TEXT);";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    version: u8,
    enabled: bool,
    habits: Stats,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stats {
    samples: u32,
    open: f32,
    follow: f32,
    guard: f32,
    dodge: f32,
    distance: f32,
}
fn directory() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?)
            .join("HaiyueCharacterStudio/Trial"),
    )
}
fn read_small(file: &Path, limit: u64) -> Result<String> {
    let mut s = String::new();
    std::fs::File::open(file)?
        .take(limit + 1)
        .read_to_string(&mut s)?;
    ensure!(s.len() as u64 <= limit, "记录过大");
    Ok(s)
}
fn parse(data: &str) -> Result<Export> {
    let m: Export = serde_json::from_str(data)?;
    let h = &m.habits;
    let total = h.open + h.follow + h.guard + h.dodge;
    ensure!(
        m.version == 1
            && h.samples <= 1_000_000
            && [h.open, h.follow, h.guard, h.dodge]
                .iter()
                .all(|x| (0.0..=42.).contains(x))
            && (0.0..=4000.).contains(&h.distance)
            && h.distance <= 96. * h.open + 0.01
            && total <= 40.01
            && total <= h.samples as f32 + 0.01
            && (h.samples == 0 || total >= 0.99),
        "无效战斗习惯"
    );
    Ok(m)
}
impl Stats {
    fn style(&self) -> &'static str {
        if self.samples < 4 {
            "还在观察"
        } else if (1. + self.guard + self.dodge) / (4. + self.open + self.guard + self.dodge) > 0.48
        {
            if self.guard >= self.dodge {
                "格挡反击"
            } else {
                "翻滚闪避"
            }
        } else if (2. + self.follow) / (3. + self.follow + self.open) > 0.53 {
            "连续进攻"
        } else {
            "单次出手"
        }
    }
    fn summary(&self) -> String {
        let range = if self.open >= 0.5 {
            format!("，近期平均起手距离 {:.0} 像素", self.distance / self.open)
        } else {
            String::new()
        };
        format!(
            "《潮汐栈桥》游戏习惯（{} 次手动近战动作，近期加权）倾向{}{}。",
            self.samples,
            self.style(),
            range
        )
    }
}
pub fn relevant(q: &str) -> bool {
    [
        "游戏习惯",
        "战斗习惯",
        "游戏风格",
        "潮汐栈桥",
        "格挡",
        "连招",
        "翻滚",
        "陪玩战术",
        "陪我玩坦克",
        "我的打法",
        "战斗偏好",
    ]
    .iter()
    .any(|s| q.contains(s))
}
impl Memory {
    fn battle_syncing(&self) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM battle_profile WHERE scope=? AND sync=1)",
            [&self.scope],
            |r| r.get(0),
        )?)
    }
    fn consent(&self, on: bool) -> Result<()> {
        self.db.execute("INSERT INTO battle_profile(scope,sync) VALUES(?,?) ON CONFLICT(scope) DO UPDATE SET sync=excluded.sync",
        params![self.scope,on])?;
        Ok(())
    }
    fn refresh_file(&self, path: &Path) -> Result<()> {
        if !self.battle_syncing()? || !path.try_exists()? {
            return Ok(());
        }
        let raw = read_small(path, 2048)?;
        let export = parse(&raw)?;
        // F8 clears even while N has paused collection.
        if !export.enabled && export.habits.samples > 0 {
            return Ok(());
        }
        let value = (export.habits.samples > 0).then_some(raw);
        self.db.execute(
            "UPDATE battle_profile SET data=?1 WHERE scope=?2 AND sync=1 AND data IS NOT ?1",
            params![value, self.scope],
        )?;
        Ok(())
    }
    pub fn refresh_battle(&self) -> Result<()> {
        self.refresh_file(&directory()?.join("habits-v1.json"))
    }
    fn battle(&self) -> Result<Option<Stats>> {
        let data = self
            .db
            .query_row(
                "SELECT data FROM battle_profile WHERE scope=? AND data IS NOT NULL",
                [&self.scope],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        data.map(|d| parse(&d).map(|e| e.habits)).transpose()
    }
    pub fn battle_summary(&self) -> Result<Option<String>> {
        Ok(self.battle()?.map(|h| h.summary()))
    }
    pub fn battle_command(&self, cmd: &str) -> Result<String> {
        match cmd {
            "开启战斗同步" => self.consent(true)?,
            "关闭战斗同步" => self.consent(false)?,
            "忘记战斗习惯" => {
                self.db
                    .execute("DELETE FROM battle_profile WHERE scope=?", [&self.scope])?;
                return Ok("已删除此范围的战斗记忆并关闭同步。栈桥原始统计可用 F8 清空。".into());
            }
            _ => {}
        }
        let status = if self.battle_syncing()? {
            "同步已开启"
        } else {
            "同步已关闭"
        };
        let ok = self.refresh_battle().is_ok();
        let summary = self.battle_summary()?.unwrap_or_else(|| {
            "暂无样本。在 Windows 版栈桥手动近战后，输入「开启战斗同步」。".into()
        });
        Ok(format!(
            "{status}。{summary}{}",
            if ok {
                ""
            } else {
                "本机记录读取失败，已保留上次有效数据。"
            }
        ))
    }
    pub fn tank_style(&self) -> Result<&'static str> {
        Ok(
            if self
                .battle()?
                .is_some_and(|h| h.samples >= 8 && h.style() == "连续进攻")
            {
                "press"
            } else {
                "guard"
            },
        )
    }
}
pub use crate::scene_text::describe;
pub fn tide_snapshot() -> Result<String> {
    let path = directory()?.join("scene-v1.json");
    let msg = "请先在 Windows 版潮汐栈桥按 F7，再于 30 秒内查询。";
    if !path
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|t| t.as_secs() < 30)
    {
        return Ok(msg.into());
    }
    let s: Scene = serde_json::from_str(&read_small(&path, 4096)?)?;
    ensure!(s.valid("tide-v1"), "场景快照无效");
    Ok(describe(&s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn opt_in_reopen_budget_isolation_pause_and_erasure() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "pet-battle-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let path = root.join("memory.db");
        let file = root.join("habits.json");
        let chain = r#"{"version":1,"enabled":true,"habits":{"samples":24,"open":6,"follow":12,"guard":0,"dodge":0,"distance":168}}"#;
        let guard = r#"{"version":1,"enabled":true,"habits":{"samples":12,"open":1,"follow":0,"guard":9,"dodge":0,"distance":30}}"#;
        let cleared = r#"{"version":1,"enabled":false,"habits":{"samples":0,"open":0,"follow":0,"guard":0,"dodge":0,"distance":0}}"#;
        fs::write(&file, chain)?;
        {
            let db = Memory::open(&path, "whale/tide")?;
            db.refresh_file(&file)?;
            assert!(db.battle_summary()?.is_none());
            db.consent(true)?;
            db.refresh_file(&file)?;
            db.refresh_file(&file)?;
            assert_eq!(db.tank_style()?, "press");
            assert_eq!(db.recall("我的游戏习惯", 1024)?.len(), 1);
            assert!(db.context("游戏习惯")?.unwrap().contains("连续进攻"));
            assert!(db.context("帮我写报告")?.is_none());
            assert!(db.recall("游戏习惯", 10)?.is_empty());
        }
        {
            let mut db = Memory::open(&path, "whale/tide")?;
            assert_eq!(db.tank_style()?, "press");
            for other in ["maple/tide", "whale", "whale/B"] {
                assert!(Memory::open(&path, other)?.battle_summary()?.is_none());
            }
            db.consent(false)?;
            fs::write(&file, guard)?;
            db.refresh_file(&file)?;
            assert_eq!(db.tank_style()?, "press");
            db.consent(true)?;
            db.refresh_file(&file)?;
            assert_eq!(db.tank_style()?, "guard");
            let valid = db.battle_summary()?;
            for invalid in [
                guard.replace("30}", "999}"),
                "x".repeat(2049),
                guard.replace("version", "unknown"),
            ] {
                fs::write(&file, invalid)?;
                assert!(db.refresh_file(&file).is_err());
                assert_eq!(db.battle_summary()?, valid);
            }
            fs::write(&file, cleared)?;
            db.refresh_file(&file)?;
            assert!(db.battle_summary()?.is_none());
            fs::write(&file, guard)?;
            db.refresh_file(&file)?;
            db.battle_command("忘记战斗习惯")?;
            assert!(!db.battle_syncing()? && db.battle_summary()?.is_none());
            db.consent(true)?;
            db.refresh_file(&file)?;
            db.clear()?;
            assert!(!db.battle_syncing()? && db.battle_summary()?.is_none());
        }
        fs::remove_file(file)?;
        fs::remove_file(path)?;
        fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    #[ignore = "use HAIYUE_BATTLE_FIXTURE from CharacterStudio live test"]
    fn native_game_to_pet() -> Result<()> {
        let dir =
            PathBuf::from(std::env::var_os("HAIYUE_BATTLE_FIXTURE").context("fixture folder")?);
        let scene: Scene = serde_json::from_str(&read_small(&dir.join("scene-v1.json"), 4096)?)?;
        assert!(scene.valid("tide-v1") && !scene.valid("tank-v1"));
        let msg = describe(&scene);
        assert!(msg.contains("断桥") && msg.contains("攻击可用"));
        let db = Memory::open(Path::new(":memory:"), "whale/test")?;
        db.consent(true)?;
        db.refresh_file(&dir.join("habits-v1.json"))?;
        assert_eq!(db.tank_style()?, "press");
        println!(
            "{} → {} → {}",
            msg,
            db.context("我的打法")?.unwrap(),
            db.tank_style()?
        );
        Ok(())
    }
}
