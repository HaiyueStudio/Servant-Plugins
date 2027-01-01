//! Private statistics. The host database is never opened by the extension.
use anyhow::{Result, ensure};
use rusqlite::Connection;
use std::path::Path;
pub struct Memory {
    pub db: Connection,
    pub scope: String,
}
impl Memory {
    pub fn open(path: &Path, scope: &str) -> Result<Self> {
        ensure!(!scope.is_empty() && scope.len() <= 512 && !scope.chars().any(char::is_control));
        let db = Connection::open(path)?;
        db.execute_batch("PRAGMA trusted_schema=OFF;PRAGMA secure_delete=ON;")?;
        db.execute_batch(crate::battle::SCHEMA)?;
        db.execute_batch(crate::rhythm::SCHEMA)?;
        Ok(Self {
            db,
            scope: scope.into(),
        })
    }
    pub fn local(scope: &str) -> Result<Self> {
        let dir = crate::pipe::home()?.join("play");
        std::fs::create_dir_all(&dir)?;
        Self::open(&dir.join("profiles.sqlite3"), scope)
    }
    pub fn clear(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        for table in [
            "play_share",
            "play_opt",
            "play_bias",
            "play_team",
            "driver_pace",
            "battle_profile",
        ] {
            tx.execute(&format!("DELETE FROM {table} WHERE scope=?"), [&self.scope])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn recall(&self, q: &str, limit: usize) -> Result<Vec<String>> {
        let mut result = vec![];
        if crate::battle::relevant(q) {
            if let Some(s) = self.battle_summary()? {
                result.push(s)
            }
            if self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM play_share WHERE scope=?)",
                [&self.scope],
                |r| r.get::<_, bool>(0),
            )? && let Some(s) = self.play_summary()?
            {
                result.push(s)
            }
        }
        let mut left = limit;
        result.retain(|s| {
            if s.len() <= left {
                left -= s.len();
                true
            } else {
                false
            }
        });
        Ok(result)
    }
    pub fn context(&self, q: &str) -> Result<Option<String>> {
        let items = self.recall(q, 1024)?;
        Ok((!items.is_empty()).then(|| items.join("\n")))
    }
}
