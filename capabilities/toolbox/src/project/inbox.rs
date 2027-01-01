//! Optional desktop.inbox/v1 worker. A fresh, read-only connection on every
//! sample checks the live grant. Never query, decrypt, take or acknowledge body text.
use super::{Grant, valid};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Subscribe {
        scope: String,
        projects: Vec<String>,
    },
    Poll {
        scope: String,
    },
}

#[derive(Default)]
struct Session {
    scope: Option<String>,
    channels: Vec<(String, i64, String)>,
}

impl Session {
    fn read(&mut self, db: &Connection, req: Request) -> Result<Value> {
        let tx = db.unchecked_transaction()?;
        let (scope, mut channels) = match req {
            Request::Subscribe { scope, projects } => {
                ensure!(self.scope.is_none() && crate::valid_scope(&scope));
                ensure!((1..=6).contains(&projects.len()));
                let mut unique = HashSet::new();
                let mut channels = Vec::new();
                for name in projects {
                    ensure!(valid(&name) && unique.insert(name.clone()));
                    let g = super::local(&tx, &scope, &name)?;
                    g.check(true)?;
                    channels.push((name, g.id, g.subscription_key(&tx)?));
                }
                (scope, channels)
            }
            Request::Poll { scope } => {
                ensure!(self.scope.as_ref() == Some(&scope));
                (scope, self.channels.clone())
            }
        };
        let mut items = Vec::new();
        let mut live = Vec::new();
        for (project, owner, binding) in channels.drain(..) {
            let grant=tx.query_row(
                "SELECT mode FROM grants WHERE id=? AND scope=? AND project=? AND digest=? AND expires>unixepoch()",
                params![owner,scope,project,binding], |r| Ok(Grant{id:owner,mode:r.get(0)?})
            ).optional()?;
            if !grant.is_some_and(|g| g.check(true).is_ok()) {
                continue;
            }
            // Only versioned messages have reliable, explicit delivery metadata.
            let (waiting, latest): (u32, i64) = tx.query_row(
                "SELECT count(*),coalesce(max(m.id),0) FROM messages m
                 JOIN mail_delivery d ON m.id=d.message
                 WHERE m.owner=? AND m.direction=1 AND d.version=2 AND d.taken IS NULL",
                [owner],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            items.push(json!({"project":project,"waiting":waiting,"latest":latest}));
            live.push((project, owner, binding));
        }
        tx.commit()?;
        self.scope = Some(scope);
        self.channels = live;
        Ok(json!({"items":items}))
    }
}

fn open_readonly() -> Result<Connection> {
    let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?)
        .join("HaiyuePet/tools/mailboxes.sqlite3");
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_millis(200))?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    Ok(db)
}

pub fn serve() -> Result<()> {
    let manifest = json!({"id":"tools","version":env!("CARGO_PKG_VERSION"),
        "permissions":["inbox.counts","actor.scope"],
        "provides":[{"name":"desktop.inbox","major":1,"method":"desktop.inbox"}]});
    let mut session = Session::default();
    let mut stopped = false;
    crate::service::serve_manifest(
        manifest,
        false,
        |p| {
            ensure!(!stopped, "后台监听已停止");
            let reply = (|| -> Result<Value> {
                let req = serde_json::from_value(p.clone())?;
                session.read(&open_readonly()?, req)
            })();
            match reply {
                Ok(v) => Ok(v),
                Err(e)
                    if e.downcast_ref::<rusqlite::Error>()
                        .and_then(|x| x.sqlite_error_code())
                        .is_some_and(|code| {
                            matches!(
                                code,
                                rusqlite::ErrorCode::DatabaseBusy
                                    | rusqlite::ErrorCode::DatabaseLocked
                            )
                        }) =>
                {
                    Ok(json!({"busy":true}))
                }
                Err(_) => {
                    stopped = true;
                    anyhow::bail!("请检查项目、授权范围、接收方向或工具箱版本")
                }
            }
        },
        || {},
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: &str = "whale/fixture";
    fn start(names: &[&str]) -> Request {
        Request::Subscribe {
            scope: S.into(),
            projects: names.iter().map(|s| s.to_string()).collect(),
        }
    }
    fn poll() -> Request {
        Request::Poll { scope: S.into() }
    }
    #[test]
    fn read_only_grants_and_non_consuming_counts() -> Result<()> {
        let db = Connection::open_in_memory()?;
        super::super::schema(&db)?;
        for (name, mode) in [("one", "both"), ("two", "in"), ("out", "out")] {
            super::super::grant(&db, S, name, mode)?;
        }
        let one = super::super::local(&db, S, "one")?;
        let first = one.send(&db, true, "private text")?;
        one.send(&db, false, "outgoing")?;
        let mut s = Session::default();
        for names in [
            &["one", "one"][..],
            &["one", "missing"],
            &["one", "out"],
            &[],
        ] {
            assert!(s.read(&db, start(names)).is_err() && s.channels.is_empty());
        }
        db.execute_batch("PRAGMA query_only=ON")?;
        let status = s.read(&db, start(&["one", "two"]))?;
        assert_eq!(
            status,
            json!({"items":[{"project":"one","waiting":1,"latest":first},{"project":"two","waiting":0,"latest":0}]})
        );
        assert_eq!(status, s.read(&db, poll())?);
        assert!(s.read(&db, start(&["two"])).is_err());
        assert!(
            s.read(
                &db,
                Request::Poll {
                    scope: "maple/fixture".into()
                }
            )
            .is_err()
        );
        db.execute_batch("PRAGMA query_only=OFF")?;
        assert_eq!(one.state(&db, true, first)?, "waiting");
        assert_eq!(one.next(&db, true)?.unwrap().0, first);
        assert_eq!(s.read(&db, poll())?["items"][0]["waiting"], 0);
        db.execute("DELETE FROM grants WHERE project='one'", [])?;
        super::super::grant(&db, S, "one", "in")?;
        assert_eq!(
            s.read(&db, poll())?["items"],
            json!([{"project":"two","waiting":0,"latest":0}])
        );
        db.execute("UPDATE grants SET expires=0", [])?;
        assert_eq!(s.read(&db, poll())?["items"], json!([]));
        Ok(())
    }
    #[test]
    fn rejects_other_operations_and_payloads() {
        for p in [
            json!({"op":"command","scope":S,"text":"发送项目 a | b"}),
            json!({"op":"poll","scope":S,"text":"extra"}),
            json!({"op":"subscribe","projects":["a"],"scope":S,"command":"run"}),
        ] {
            assert!(serde_json::from_value::<Request>(p).is_err());
        }
    }
}
