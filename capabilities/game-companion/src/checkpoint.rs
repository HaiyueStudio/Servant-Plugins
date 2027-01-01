//! One last stable board per supported game. No chat, input events or strategy history.
use crate::arcade::{CATALOG, Game};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

pub struct Checkpoints(Connection);
impl Checkpoints {
    pub fn open(root: &Path) -> Result<Self> {
        std::fs::create_dir_all(root)?;
        let db = Connection::open(root.join("resume.sqlite3"))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS boards(id TEXT UNIQUE, state TEXT NOT NULL);",
        )?;
        Ok(Self(db))
    }
    pub fn save(&self, g: Game, data: &str) -> Result<()> {
        ensure!(g.saves() && data.len() <= 32768);
        let state: serde_json::Value = serde_json::from_str(data)?;
        if state.is_null() {
            self.0.execute("DELETE FROM boards WHERE id=?", [g.id])?;
        } else {
            ensure!(state.is_object());
            self.0.execute(
                "INSERT OR REPLACE INTO boards(id,state) VALUES(?,?)",
                [g.id, data],
            )?;
        }
        Ok(())
    }
    pub fn read(&self, g: Game) -> Result<Option<String>> {
        let data: Option<String> = self
            .0
            .query_row("SELECT state FROM boards WHERE id=?", [g.id], |r| r.get(0))
            .optional()?;
        if let Some(data) = data {
            ensure!(data.len() <= 32768);
            let state: serde_json::Value = serde_json::from_str(&data)?;
            return Ok(Some(state.to_string()));
        }
        Ok(None)
    }
    pub fn latest(&self) -> Result<Option<Game>> {
        let id: Option<String> = self
            .0
            .query_row(
                "SELECT id FROM boards ORDER BY rowid DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(CATALOG
            .iter()
            .copied()
            .find(|g| g.saves() && Some(g.id) == id.as_deref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arcade::{GEMS, GLOBE, MINE};
    #[test]
    fn restart_and_clear() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("pet-resume-{}", std::process::id()));
        let db = Checkpoints::open(&dir)?;
        for g in [MINE, GLOBE, GEMS] {
            db.save(g, r#"{"moves":17}"#)?;
        }
        drop(db);
        let db = Checkpoints::open(&dir)?;
        for g in [GEMS, GLOBE, MINE] {
            assert_eq!(db.latest()?, Some(g));
            assert_eq!(db.read(g)?.unwrap(), r#"{"moves":17}"#);
            db.save(g, "null")?;
        }
        assert!(db.latest()?.is_none());
        assert!(db.save(MINE, "{};alert(1)").is_err());
        drop(db);
        std::fs::remove_file(dir.join("resume.sqlite3"))?;
        std::fs::remove_dir(dir)?;
        Ok(())
    }
}
