//! Per-game tendencies and bounded team statistics. Volatile unless the owner
//! enabled learning before opening the game. Never persist the scene itself.
use crate::{
    arcade::{FPS, Game, INK, PATH, PONG, POOL, POOL3, TANK},
    memory::Memory,
};
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
pub(crate) mod pace;
pub const PACE_MIN_ROUNDS: i64 = 2;
pub const PACE_MIN_TREND: i64 = 60;
pub const SCHEMA:&str="CREATE TABLE IF NOT EXISTS play_opt(scope TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS play_share(scope TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS driver_pace(scope TEXT,driver TEXT,version TEXT,rounds INTEGER,pace INTEGER,success INTEGER,PRIMARY KEY(scope,driver,version));
CREATE TABLE IF NOT EXISTS pace_recent(
    scope TEXT NOT NULL,driver TEXT NOT NULL,version TEXT NOT NULL,round_no INTEGER NOT NULL,
    won INTEGER NOT NULL,samples INTEGER NOT NULL,measured INTEGER NOT NULL,applied INTEGER,
    PRIMARY KEY(scope,driver,version,round_no));
CREATE TRIGGER IF NOT EXISTS forget_recent AFTER DELETE ON driver_pace BEGIN
    DELETE FROM pace_recent WHERE scope=old.scope AND driver=old.driver AND version=old.version;
END;
CREATE TABLE IF NOT EXISTS pace_follow(scope TEXT PRIMARY KEY);
CREATE TRIGGER IF NOT EXISTS revoke_follow AFTER DELETE ON play_opt BEGIN DELETE FROM pace_follow WHERE scope=old.scope; END;
CREATE TABLE IF NOT EXISTS pace_grant(scope TEXT PRIMARY KEY,grant_id BLOB);
CREATE TRIGGER IF NOT EXISTS revoke_pace AFTER DELETE ON play_opt BEGIN DELETE FROM pace_grant WHERE scope=old.scope; END;
CREATE TABLE IF NOT EXISTS play_team(scope TEXT NOT NULL,game TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(scope,game));
CREATE TABLE IF NOT EXISTS play_bias(scope TEXT NOT NULL,game TEXT NOT NULL,bias INTEGER NOT NULL,PRIMARY KEY(scope,game));";
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rhythm {
    pub count: u32,
    pub bias: i16,
    pub locked: bool,
    #[serde(default)]
    pub profile: Option<crate::team::Profile>,
}
pub fn supported(g: Game) -> bool {
    matches!(g, TANK | FPS | PONG | INK | POOL | POOL3 | PATH)
}
impl Rhythm {
    pub fn valid(&self) -> bool {
        self.profile
            .as_ref()
            .is_none_or(|p| p.valid() && p.n >= self.count.min(1_000_000))
            && self.count < 10_000_000
            && (-100..=100).contains(&self.bias)
    }
    #[allow(dead_code)] // formatted by the partner, not the host
    pub fn describe(&self, style: &str, game: &str) -> String {
        let label = if style == "press" { "进攻" } else { "防守" };
        let unit = match game {
            "ink-v1" => "次落笔",
            "path-v1" => "次落子",
            "pool-v1" | "pool3-v1" => "次出杆",
            _ => "个有效操作时段",
        };
        let tracking = if self.locked {
            "已手动锁定"
        } else if self.count < 6 {
            "观察中"
        } else {
            "动态调整"
        };
        format!(
            "当前战术为{label}（{tracking}）。已观察 {} {unit}。",
            self.count
        )
    }
}
impl Memory {
    pub fn learns_play(&self) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM play_opt WHERE scope=?)",
            [&self.scope],
            |r| r.get(0),
        )?)
    }
    pub fn play_command(&self, cmd: &str) -> Result<String> {
        match cmd {
            "允许聊天引用陪玩习惯" => {
                self.db
                    .execute("INSERT OR IGNORE INTO play_share VALUES(?)", [&self.scope])?;
                return Ok("仅在询问游戏习惯时，聊天可引用本档案的统计摘要。".into());
            }
            "禁止聊天引用陪玩习惯" => {
                self.db
                    .execute("DELETE FROM play_share WHERE scope=?", [&self.scope])?;
                return Ok("已停止在聊天中引用陪玩习惯。".into());
            }
            "开启快速跟随" => {
                self.db.execute(
                    "INSERT OR IGNORE INTO pace_follow SELECT scope FROM play_opt WHERE scope=?",
                    [&self.scope],
                )?;
                if !self.learns_play()? {
                    return Ok("请先开启陪玩学习。快速跟随仍关闭。".into());
                }
            }
            "关闭快速跟随" => {
                self.db
                    .execute("DELETE FROM pace_follow WHERE scope=?", [&self.scope])?;
            }
            "开启陪玩学习" => {
                self.db
                    .execute("INSERT OR IGNORE INTO play_opt VALUES(?)", [&self.scope])?;
            }
            "关闭陪玩学习" => {
                self.db
                    .execute("DELETE FROM play_opt WHERE scope=?", [&self.scope])?;
            }
            "忘记陪玩习惯" => {
                let tx = self.db.unchecked_transaction()?;
                tx.execute("DELETE FROM play_share WHERE scope=?", [&self.scope])?;
                tx.execute("DELETE FROM play_opt WHERE scope=?", [&self.scope])?;
                tx.execute("DELETE FROM play_bias WHERE scope=?", [&self.scope])?;
                tx.execute("DELETE FROM driver_pace WHERE scope=?", [&self.scope])?;
                tx.execute("DELETE FROM play_team WHERE scope=?", [&self.scope])?;
                tx.commit()?;
                return Ok("已删除当前范围的陪玩偏好并关闭跨局学习。".into());
            }
            _ => {}
        }
        let tx = self.db.unchecked_transaction()?;
        let enabled = self.learns_play()?;
        let text = if enabled {
            "跨局学习已开启，从新开游戏起更新。"
        } else if cmd == "关闭陪玩学习" {
            "跨局学习已关闭，保留已有偏好。"
        } else {
            "跨局学习已关闭，单局内仍可调整。"
        };
        let fast: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pace_follow WHERE scope=?)",
            [&self.scope],
            |r| r.get(0),
        )?;
        let mut summary = if enabled && fast {
            "\n快速跟随已开启，只影响下次开局。节奏更接近不保证胜率提高。".to_string()
        } else if enabled {
            "\n快速跟随已关闭，使用长期节奏。可用 /play 开启快速跟随 试用。".to_string()
        } else {
            String::new()
        };
        {
            let mut stmt = tx.prepare(
                "SELECT driver,version FROM driver_pace WHERE scope=? ORDER BY rowid DESC LIMIT 5",
            )?;
            for key in stmt.query_map([&self.scope], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })? {
                let (game, version) = key?;
                let Some(h) = pace::History::read(&tx, &self.scope, &game, &version)? else {
                    continue;
                };
                let state = if !enabled {
                    "已停用".into()
                } else if h.invalid {
                    "记录异常，恢复默认".into()
                } else if let Some(rate) = h.next(enabled) {
                    if rate != h.baseline {
                        format!("可用于新局，近期调整至 {rate}")
                    } else {
                        "可用于新局".into()
                    }
                } else if h.rounds < PACE_MIN_ROUNDS {
                    "观察中".into()
                } else {
                    "恢复默认".into()
                };
                summary.push_str(&format!(
                    "\n{game} v{version} · {} 局 · 节奏 {} · 成功趋势 {}% · {state}",
                    h.rounds, h.baseline, h.trend
                ));
            }
        }
        tx.commit()?;
        Ok(format!(
            "{}{}{}",
            text,
            summary,
            self.play_summary()?.unwrap_or_default()
        ))
    }
    pub fn remember_play(&self, g: Game, r: &Rhythm) -> Result<()> {
        if !supported(g) || !r.valid() || r.count < 6 || r.locked {
            return Ok(());
        }
        self.update_profile(g, r.profile.as_ref(), r.bias)
    }
    fn bias(&self, g: Game) -> Result<Option<i16>> {
        Ok(self
            .db
            .query_row(
                "SELECT bias FROM play_bias WHERE scope=?1 AND game=?2",
                params![self.scope, g.id],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn play_summary(&self) -> Result<Option<String>> {
        let mut s = String::new();
        for g in [TANK, FPS, PONG, INK, POOL, POOL3, PATH] {
            if let Some(b) = self.bias(g)? {
                let t = if g == INK {
                    if b >= 35 {
                        "快速落笔"
                    } else if b <= -35 {
                        "慢速落笔"
                    } else {
                        "匀速落笔"
                    }
                } else if g == PATH {
                    if b >= 35 {
                        "连续得分"
                    } else if b <= -35 {
                        "逐步铺路"
                    } else {
                        "混合走法"
                    }
                } else if matches!(g, POOL | POOL3) {
                    if b >= 35 {
                        "大力出杆"
                    } else if b <= -35 {
                        "轻推"
                    } else {
                        "适中力度"
                    }
                } else if b >= 35 {
                    "持续进攻"
                } else if b <= -35 {
                    "稳守"
                } else {
                    "攻守均衡"
                };
                s.push_str(&format!("{}近期偏向{t}。", g.name));
                if let Some(profile) = self.team_profile(g)? {
                    s.push_str(&profile.summary(g));
                }
            }
        }
        Ok((!s.is_empty()).then_some(s))
    }
    pub fn opening(&self, g: Game) -> Result<&'static str> {
        match self.bias(g)? {
            Some(b) if b >= 35 => Ok("press"),
            Some(b) if b <= -35 => Ok("guard"),
            _ if g == TANK || g == FPS => self.tank_style(),
            _ => Ok("guard"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn active_games_persist_separately_and_respect_consent() -> Result<()> {
        let file = std::env::temp_dir().join(format!(
            "pet-rhythm-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut r = Rhythm {
            count: 6,
            bias: 80,
            locked: false,
            profile: None,
        };
        {
            let db = Memory::open(&file, "whale/demo")?;
            db.remember_play(FPS, &r)?;
            assert!(db.play_summary()?.is_none());
            db.play_command("开启陪玩学习")?;
            db.remember_play(FPS, &r)?;
            for game in [INK, POOL, POOL3] {
                db.remember_play(game, &r)?;
            }
            r.bias = -71;
            db.remember_play(PONG, &r)?;
            assert!(db.context("我的游戏习惯")?.is_none());
            db.play_command("允许聊天引用陪玩习惯")?;
            assert!(db.context("我的游戏习惯")?.unwrap().contains(FPS.name));
            assert!(db.context("帮我写份报告")?.is_none());
        }
        {
            let mut db = Memory::open(&file, "whale/demo")?;
            assert_eq!(db.opening(FPS)?, "press");
            assert_eq!(db.opening(PONG)?, "guard");
            for game in [INK, POOL, POOL3] {
                assert_eq!(db.opening(game)?, "press");
            }
            let summary = db.play_summary()?.unwrap();
            assert!(summary.contains("快速落笔") && summary.contains("大力出杆"));
            assert_eq!(db.opening(TANK)?, "guard");
            assert!(Memory::open(&file, "maple/demo")?.play_summary()?.is_none());
            assert!(Memory::open(&file, "whale")?.play_summary()?.is_none());
            r.locked = true;
            db.remember_play(FPS, &r)?;
            assert_eq!(db.opening(FPS)?, "press");
            r.locked = false;
            r.count = 3;
            db.remember_play(FPS, &r)?;
            assert_eq!(db.opening(FPS)?, "press");
            r.count = 22;
            db.remember_play(FPS, &r)?;
            assert_eq!(db.opening(FPS)?, "guard");
            db.play_command("关闭陪玩学习")?;
            r.bias = 76;
            db.remember_play(FPS, &r)?;
            assert_eq!(db.opening(FPS)?, "guard");
            db.play_command("忘记陪玩习惯")?;
            assert!(db.play_summary()?.is_none());
            db.play_command("开启陪玩学习")?;
            db.remember_play(PONG, &r)?;
            db.clear()?;
            assert!(db.play_summary()?.is_none() && !db.learns_play()?);
        }
        std::fs::remove_file(file)?;
        Ok(())
    }
}
