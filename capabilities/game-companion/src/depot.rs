//! Side-by-side game packages. Only committed SQLite pointers can publish a provider.
use crate::{
    bridge::{Process, token},
    coach::{Mode, Policy, Scene},
    evolution::{self, Feedback, Report},
    game_catalog::Catalog,
    package_files::{read, regular},
    wire::Snapshot,
};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Write,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[path = "adaptive.rs"]
mod adaptive;
#[path = "arena.rs"]
mod arena;
#[path = "confidence.rs"]
mod confidence;
#[path = "cube.rs"]
mod cube;
#[path = "paper.rs"]
mod paper;
#[path = "training.rs"]
mod training;
pub use training::Mentor;
#[path = "academy.rs"]
mod academy;
#[path = "candidates.rs"]
mod candidates;
#[path = "growth.rs"]
mod growth;
#[path = "library.rs"]
mod library;
#[path = "player.rs"]
mod player;
#[path = "practice.rs"]
mod practice;
#[path = "research.rs"]
mod research;
#[path = "strategy_fit.rs"]
mod strategy_fit;
pub use library::Edition;
#[path = "racing.rs"]
mod racing;
pub use candidates::{Ticket, kits};
pub struct Package {
    pub generated: bool,
    code: String,
    pub id: String,
    pub version: String,
    pub hash: String,
    pub manifest: Value,
    pub policy: bool,
    pub schema: u32,
    pub pinned: bool,
    path: PathBuf,
    raw: Vec<u8>,
    binary: File,
}
fn version(s: &str) -> Result<[u32; 3]> {
    let v = s
        .split('.')
        .map(|n| n.parse::<u32>())
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(v.len() == 3 && s == format!("{}.{}.{}", v[0], v[1], v[2]));
    Ok([v[0], v[1], v[2]])
}
fn valid_id(s: &str) -> bool {
    (3..=72).contains(&s.len())
        && s.contains('.')
        && s.split('.').all(|p| {
            p.starts_with(|c: char| c.is_ascii_lowercase())
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
fn check_hash(h: &str) -> Result<()> {
    ensure!(h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    Ok(())
}
impl Package {
    pub fn inspect(path: &Path) -> Result<Self> {
        regular(path, true)?;
        ensure!(
            fs::read_dir(path)?.count() == 2,
            "陪玩包只允许清单与单个 exe"
        );
        let path = path.canonicalize()?;
        let raw = read(&path.join("plugin.json"), 32768)?;
        let manifest: Value = serde_json::from_slice(&raw)?;
        let id = manifest["id"].as_str().context("缺少 ID")?.to_owned();
        let ver = manifest["version"].as_str().context("缺少版本")?.to_owned();
        let exe = manifest["entry"].as_str().context("缺少程序名")?;
        version(&ver)?;
        ensure!(
            valid_id(&id)
                && exe.len() <= 80
                && exe.strip_suffix(".exe").is_some_and(|s| !s.is_empty()
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)))
        );
        let pinned = manifest == crate::protocol::manifest(true);
        let generated = manifest.get("ranker").is_some();
        let policy = !generated && manifest["provides"][1]["name"] == "game.policy";
        let schema = u32::try_from(manifest["state_schema"].as_u64().context("数据版本")?)?;
        ensure!(matches!(schema, 1 | 2), "不支持的数据版本");
        if !pinned && !generated {
            ensure!(!kits().contains(&id.as_str()), "此 ID 保留给已验证的运行时");
            let mut services =
                vec![json!({"name":"game.session","major":1,"method":"game.request"})];
            if policy {
                services.push(json!({"name":"game.policy","major":1,"method":"game.request"}));
            }
            ensure!(
                !id.starts_with("haiyue.")
                    && manifest
                        == json!({"manifest_version":1,"id":id,"version":ver,"target":"x86_64-pc-windows-msvc",
                "entry":exe,"args":["--stdio"],"protocol":{"min":1,"max":1},"activation":"on_demand","state_schema":schema,
                "provides":services,"requires":[],"permissions":["game.window","presentation.suggest"]}),
                "不兼容的服务、保留 ID 或额外权限"
            );
        }
        let file = path.join(exe);
        regular(&file, false)?;
        let mut binary = File::options().read(true).share_mode(1).open(file)?;
        ensure!((2..=240 << 20).contains(&binary.metadata()?.len()));
        let mut hash = Sha256::new();
        std::io::copy(&mut binary, &mut hash)?;
        let code = hash.finalize();
        if generated {
            candidates::validate(&manifest, &id, &ver, &format!("{code:x}"))?;
        }
        if pinned {
            ensure!(
                format!("{code:x}")
                    == include_str!(concat!(env!("OUT_DIR"), "/service-pins.txt"))
                        .lines()
                        .next()
                        .unwrap(),
                "原版插件摘要不匹配"
            );
        }
        let hash = format!(
            "{:x}",
            Sha256::new()
                .chain_update(Sha256::digest(&raw))
                .chain_update(code)
                .finalize()
        );
        Ok(Self {
            id,
            version: ver,
            code: format!("{code:x}"),
            hash,
            manifest,
            policy,
            schema,
            pinned,
            generated,
            path,
            raw,
            binary,
        })
    }
    fn exe(&self) -> &str {
        self.manifest["entry"].as_str().unwrap()
    }
    fn stage(&mut self, base: &Path) -> Result<PathBuf> {
        use std::io::Seek;
        let dest = base.join(&self.hash);
        if !dest.try_exists()? {
            let tmp = base.join(token()?);
            fs::create_dir(&tmp)?;
            let mut m = File::create_new(tmp.join("plugin.json"))?;
            m.write_all(&self.raw)?;
            m.sync_all()?;
            drop(m);
            let mut output = File::create_new(tmp.join(self.exe()))?;
            self.binary.rewind()?;
            std::io::copy(&mut self.binary, &mut output)?;
            output.sync_all()?;
            drop(output);
            ensure!(Self::inspect(&tmp)?.hash == self.hash);
            fs::rename(tmp, &dest)?;
        }
        Ok(dest)
    }
    pub(crate) fn start(&self, stop: Arc<AtomicBool>, replay: bool) -> Result<Process> {
        let mut cmd = Command::new(self.path.join(self.exe()));
        cmd.current_dir(&self.path).arg("--stdio");
        if !self.pinned && !self.generated {
            return Process::isolated(cmd, &self.manifest, replay, stop);
        }
        Process::connect(cmd, &self.manifest, replay, stop)
    }
    pub(crate) fn probe(&self) -> Result<Value> {
        let mut rpc = self.start(Arc::default(), true)?;
        let v = rpc.call(json!({"op":"catalog"}))?;
        let c = Catalog::parse(v.clone())?;
        ensure!(
            self.pinned || c.games.iter().all(|g| !g.adaptive && !g.tactical),
            "第三方包没有跨局记忆或战术权限"
        );
        if self.generated {
            candidates::smoke(self, &mut rpc)?;
        }
        if self.policy {
            replay(&mut rpc, Policy::default(), &[])?;
        }
        Ok(v)
    }
}
fn replay(rpc: &mut Process, p: Policy, data: &[Feedback]) -> Result<()> {
    let mut scenes = evolution::retained();
    scenes.extend(data.iter().map(|d| d.scene));
    for mode in [Mode::Auto, Mode::Manual, Mode::Locked] {
        let cases = scenes.iter().map(|s| (*s, mode)).collect::<Vec<_>>();
        let wanted = scenes.iter().map(|s| s.choose(p, mode)).collect::<Vec<_>>();
        let got = rpc.call(json!({"op":"evaluate","policy":p,"cases":cases}))?;
        ensure!(got == json!(wanted), "保留集或控制模式不一致");
    }
    Ok(())
}
pub struct Store {
    db: Connection,
    base: PathBuf,
}
#[derive(Clone)]
pub struct Route {
    pub id: String,
    pub version: String,
    pub hash: String,
    pub generation: i64,
    pub policy: bool,
    pub catalog: Catalog,
}
pub struct Review {
    pub report: Report,
    actor: String,
    route: Route,
    revision: i64,
}
fn route(db: &Connection) -> Result<Option<Route>> {
    let r=db.query_row("SELECT id,version,hash,generation,policy,catalog FROM routing JOIN providers ON selected=id JOIN builds ON current=hash WHERE NOT bad",[],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get::<_,String>(5)?))).optional()?;
    r.map(|(id, version, hash, generation, policy, c)| {
        Ok(Route {
            id,
            version,
            hash,
            generation,
            policy,
            catalog: Catalog::parse(serde_json::from_str(&c)?)?,
        })
    })
    .transpose()
}
impl Store {
    pub fn open() -> Result<Self> {
        Self::at(crate::provider_home()?)
    }
    fn at(base: PathBuf) -> Result<Self> {
        fs::create_dir_all(&base)?;
        regular(&base, true)?;
        let db = Connection::open(base.join("providers.db"))?;
        db.busy_timeout(std::time::Duration::from_millis(450))?;
        db.execute_batch("PRAGMA foreign_keys=ON;PRAGMA trusted_schema=OFF;PRAGMA secure_delete=ON;
          CREATE TABLE IF NOT EXISTS builds(hash TEXT PRIMARY KEY,provider TEXT,version TEXT,schema_no INTEGER,policy INTEGER,catalog TEXT,entry TEXT,bad INTEGER DEFAULT 0);
          CREATE TABLE IF NOT EXISTS providers(id TEXT PRIMARY KEY,current TEXT REFERENCES builds,prior TEXT REFERENCES builds);
          CREATE TABLE IF NOT EXISTS routing(selected TEXT,generation INTEGER);
          INSERT INTO routing SELECT NULL,0 WHERE NOT EXISTS(SELECT 1 FROM routing);
          CREATE TABLE IF NOT EXISTS preferences(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,revision INTEGER,settings TEXT,previous TEXT,examples TEXT,PRIMARY KEY(hash,actor));
          CREATE TABLE IF NOT EXISTS journal(n INTEGER PRIMARY KEY,stamp INTEGER DEFAULT(unixepoch()),id TEXT,hash TEXT,event TEXT,detail TEXT);")?;
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('journal') WHERE name='actor')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            let tx = db.unchecked_transaction()?;
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('journal') WHERE name='actor')",
                [],
                |r| r.get::<_, bool>(0),
            )? {
                tx.execute_batch("ALTER TABLE journal ADD COLUMN actor TEXT;
                    UPDATE journal SET detail='' WHERE event NOT IN ('安装通过','运行异常隔离','候选隔离','启用','版本及数据回退');")?;
            }
            tx.commit()?;
        }
        candidates::init(&db)?;
        practice::init(&db)?;
        player::init(&db)?;
        Ok(Self { db, base })
    }
    pub fn selected(&self) -> Result<Option<Route>> {
        route(&self.db)
    }
    pub fn list(&self) -> Result<Vec<(String, String, bool, bool)>> {
        Ok(self.db.prepare("SELECT id,version,prior IS NOT NULL,bad FROM providers JOIN builds ON current=hash UNION ALL SELECT provider,max(version),0,1 FROM builds WHERE bad AND provider NOT IN (SELECT id FROM providers) GROUP BY provider ORDER BY 1")?.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?.collect::<rusqlite::Result<_>>()?)
    }
    fn package(&self, h: &str) -> Result<Package> {
        check_hash(h)?;
        let p = Package::inspect(&self.base.join(h))?;
        ensure!(p.hash == h, "程序与批准指纹不同");
        Ok(p)
    }
    fn record(
        &self,
        actor: Option<&str>,
        id: &str,
        h: &str,
        event: &str,
        detail: &str,
    ) -> Result<()> {
        self.db.execute(
            "INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,?,?,?)",
            params![id, h, event, detail, actor],
        )?;
        Ok(())
    }
    #[cfg(test)]
    pub fn last(&self) -> String {
        self.last_for("whale")
    }
    pub fn last_for(&self, actor: &str) -> String {
        self.db
            .query_row(
                "SELECT event||' · '||id||' · '||detail FROM journal WHERE actor=? OR (actor IS NULL AND event IN ('安装通过','运行异常隔离','候选隔离','启用','版本及数据回退')) ORDER BY n DESC LIMIT 1",
                [actor],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| "暂无记录".into())
    }
    pub fn install(&mut self, p: Package, approved: &str) -> Result<Route> {
        self.publish(p, approved, None)
    }
    fn publish(
        &mut self,
        mut p: Package,
        approved: &str,
        ticket: Option<&Ticket>,
    ) -> Result<Route> {
        ensure!(
            p.generated == ticket.is_some(),
            "生成的插件必须从待审列表批准"
        );
        ensure!(approved == p.hash, "候选文件与批准指纹不匹配");
        let old:Option<(String,String,u32,bool)>=self.db.query_row("SELECT hash,version,schema_no,policy FROM providers JOIN builds ON current=hash WHERE id=?",[&p.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
        if let Some((_, ver, schema, policy)) = &old {
            ensure!(
                version(&p.version)? > version(ver)? && p.schema >= *schema && *policy == p.policy,
                "升级必须同服务、版本递增、数据兼容"
            );
        }
        ensure!(
            !self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM builds WHERE hash=? AND bad)",
                [&p.hash],
                |r| r.get::<_, bool>(0)
            )?,
            "该摘要已被隔离，请使用修复版本"
        );
        if p.generated {
            ensure!(
                !self.db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM builds WHERE hash=?)",
                    [&p.hash],
                    |q| q.get::<_, bool>(0)
                )?,
                "历史版本请从版本库切换"
            );
        }
        p.stage(&self.base)?;
        let inspect = || -> Result<Value> {
            let locked = self.package(&p.hash)?;
            let catalog = locked.probe()?;
            if let Some((h, _, _, true)) = &old {
                let mut rpc = locked.start(Arc::default(), true)?;
                let mut q = self
                    .db
                    .prepare("SELECT settings FROM preferences WHERE hash=?")?;
                let mut rows = q.query([h])?;
                while let Some(r) = rows.next()? {
                    let policy = decode(&r.get::<_, String>(0)?)?;
                    // Never send player examples to an update candidate.
                    replay(&mut rpc, policy, &[])?;
                }
            }
            Ok(catalog)
        };
        let catalog = match inspect() {
            Ok(c) => c,
            Err(e) => {
                self.db.execute("INSERT OR REPLACE INTO builds(hash,provider,version,entry,bad) VALUES(?,?,?,?,1)",params![p.hash,p.id,p.version,p.exe()])?;
                self.record(
                    None,
                    &p.id,
                    &p.hash,
                    "候选隔离",
                    "握手、摘要或契约探测失败，旧版保持不变",
                )?;
                bail!("候选已隔离，旧版保持不变。{e:#}")
            }
        };
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let existing = tx
            .query_row("SELECT current FROM providers WHERE id=?", [&p.id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?;
        ensure!(
            existing.as_ref() == old.as_ref().map(|o| &o.0),
            "版本在验证期间已变化"
        );
        tx.execute("INSERT INTO builds(hash,provider,version,schema_no,policy,catalog,entry) VALUES(?,?,?,?,?,?,?) ON CONFLICT(hash) DO UPDATE SET catalog=excluded.catalog",params![p.hash,p.id,p.version,p.schema,p.policy,catalog.to_string(),p.exe()])?;
        tx.execute("DELETE FROM preferences WHERE hash=?", [&p.hash])?;
        if let Some((h, _, _, _)) = &old {
            let rows=tx.prepare("SELECT actor,revision,settings,previous,examples FROM preferences WHERE hash=?")?.query_map([h],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,String>(4)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for (actor, rev, current, prev, examples) in rows {
                let migrate = |s: &str| -> Result<String> { Ok(encode(decode(s)?, p.schema)) };
                tx.execute(
                    "INSERT INTO preferences VALUES(?,?,?,?,?,?)",
                    params![
                        p.hash,
                        actor,
                        rev,
                        migrate(&current)?,
                        prev.as_deref().map(migrate).transpose()?,
                        examples
                    ],
                )?;
            }
        }
        if let Some(t) = ticket {
            candidates::commit(&tx, t)?;
        }
        tx.execute("INSERT INTO providers VALUES(?,?,NULL) ON CONFLICT(id) DO UPDATE SET prior=current,current=excluded.current",params![p.id,p.hash])?;
        tx.execute(
            "UPDATE routing SET selected=?,generation=generation+1",
            [&p.id],
        )?;
        tx.execute(
            "INSERT INTO journal(id,hash,event,detail) VALUES(?,?,'安装通过',?)",
            params![p.id, p.hash, p.version],
        )?;
        let selected = route(&tx)?.context("发布失败")?;
        tx.commit()?;
        Ok(selected)
    }
    pub fn select(&mut self, id: Option<&str>, rollback: bool) -> Result<()> {
        let Some(id) = id else {
            self.db.execute(
                "UPDATE routing SET selected=NULL,generation=generation+1",
                [],
            )?;
            return Ok(());
        };
        let h: String = self.db.query_row(
            "SELECT CASE WHEN ? THEN prior ELSE current END FROM providers WHERE id=?",
            params![rollback, id],
            |r| r.get(0),
        )?;
        ensure!(
            !self
                .db
                .query_row("SELECT bad FROM builds WHERE hash=?", [&h], |r| r
                    .get::<_, bool>(0))?,
            "版本已隔离"
        );
        let p = self.package(&h)?;
        let c = p.probe()?;
        let tx = self.db.transaction()?;
        if rollback {
            ensure!(
                tx.execute(
                    "UPDATE providers SET current=prior, prior=NULL WHERE id=? AND prior=?",
                    [id, &h]
                )? == 1
            );
        }
        ensure!(tx.execute("UPDATE builds SET catalog=? WHERE hash=? AND hash=(SELECT current FROM providers WHERE id=?)",params![c.to_string(),h,id])?==1);
        tx.execute(
            "UPDATE routing SET selected=?,generation=generation+1",
            [id],
        )?;
        tx.execute(
            "INSERT INTO journal(id,hash,event,detail) VALUES(?,?,?,?)",
            params![
                id,
                h,
                if rollback {
                    "版本及数据回退"
                } else {
                    "启用"
                },
                p.version
            ],
        )?;
        tx.commit()?;
        Ok(())
    }
    fn fault(&mut self, r: &Route) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if !matches!(route(&tx)?,Some(v) if v.generation==r.generation&&v.hash==r.hash) {
            return Ok(());
        }
        tx.execute("UPDATE builds SET bad=1 WHERE hash=?", [&r.hash])?;
        let restored=tx.execute("UPDATE providers SET current=prior,prior=NULL WHERE id=? AND prior IN (SELECT hash FROM builds WHERE NOT bad)",[&r.id])?==1;
        tx.execute("UPDATE routing SET generation=generation+1,selected=CASE WHEN ? THEN selected ELSE NULL END",[restored])?;
        tx.execute(
            "INSERT INTO journal(id,hash,event,detail) VALUES(?,?,'运行异常隔离',?)",
            params![
                r.id,
                r.hash,
                if restored {
                    "已恢复上一版及数据"
                } else {
                    "服务已停用"
                }
            ],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn remove(&mut self, id: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        let files = tx
            .prepare("SELECT hash,entry FROM builds WHERE provider=?")?
            .query_map([id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        tx.execute(
            "UPDATE routing SET selected=NULL,generation=generation+1 WHERE selected=?",
            [id],
        )?;
        let pending = candidates::forget(&tx, id)?;
        tx.execute("DELETE FROM providers WHERE id=?", [id])?;
        tx.execute("DELETE FROM builds WHERE provider=?", [id])?;
        tx.execute("DELETE FROM journal WHERE id=?", [id])?;
        tx.commit()?;
        for key in pending {
            candidates::clean(&self.base, &key)?;
        }
        for (h, file) in files {
            check_hash(&h)?;
            for prefix in ["probe", "run"] {
                let work = self.base.join(format!("{prefix}-{h}"));
                if work.try_exists()? {
                    regular(&work, true)?;
                    fs::remove_dir_all(work)?;
                }
            }
            let dir = self.base.join(h);
            if !dir.try_exists()? {
                continue;
            }
            regular(&dir, true)?;
            ensure!(file.ends_with(".exe") && !file.contains(['\\', '/', ':']));
            for leaf in ["plugin.json", &file] {
                let f = dir.join(leaf);
                if f.try_exists()? {
                    regular(&f, false)?;
                    // Desktop clears the active route before the retired RPC worker finishes
                    // shutdown. The worker deliberately holds a non-delete-shared image lock.
                    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
                    loop {
                        match fs::remove_file(&f) {
                            Ok(()) => break,
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                            Err(e)
                                if matches!(e.raw_os_error(), Some(5 | 32))
                                    && std::time::Instant::now() < deadline =>
                            {
                                std::thread::sleep(std::time::Duration::from_millis(35));
                            }
                            Err(e) => {
                                return Err(e).with_context(|| {
                                    format!("授权已撤销，文件仍在使用 {}", f.display())
                                });
                            }
                        }
                    }
                }
            }
            fs::remove_dir(&dir)
                .with_context(|| format!("授权已撤销，残留目录 {}", dir.display()))?;
        }
        Ok(())
    }
}
fn encode(p: Policy, schema: u32) -> String {
    if schema == 1 {
        json!([p.avoid, p.yield_lane]).to_string()
    } else {
        json!(p).to_string()
    }
}
fn decode(s: &str) -> Result<Policy> {
    let p = if s.starts_with('[') {
        let [avoid, yield_lane]: [i16; 2] = serde_json::from_str(s)?;
        Policy { avoid, yield_lane }
    } else {
        serde_json::from_str(s)?
    };
    ensure!(p.valid());
    Ok(p)
}

fn valid_route(db: &Connection, r: &Route) -> Result<()> {
    ensure!(db.query_row("SELECT EXISTS(SELECT 1 FROM routing JOIN providers ON selected=id WHERE current=? AND generation=?)",params![r.hash,r.generation],|row|row.get::<_,bool>(0))?,"已过期的服务代次");
    Ok(())
}
fn state(db: &Connection, r: &Route, actor: &str) -> Result<(i64, Policy, Vec<Feedback>)> {
    let row = db
        .query_row(
            "SELECT revision,settings,examples FROM preferences WHERE hash=? AND actor=?",
            [&r.hash, actor],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    if let Some((rev, settings, data)) = row {
        Ok((rev, decode(&settings)?, serde_json::from_str(&data)?))
    } else {
        Ok((0, Policy::default(), vec![]))
    }
}
impl Store {
    fn correction(&mut self, r: &Route, actor: &str, f: Feedback) -> Result<()> {
        let tx = self.db.transaction()?;
        valid_route(&tx, r)?;
        ensure!(r.policy && f.scene.valid() && f.preferred < 5);
        let (rev, p, mut data) = state(&tx, r, actor)?;
        data.retain(|old| old.scene != f.scene);
        if data.len() >= 128 {
            data.remove(0);
        }
        data.push(f);
        let schema = tx.query_row(
            "SELECT schema_no FROM builds WHERE hash=?",
            [&r.hash],
            |row| row.get(0),
        )?;
        tx.execute("INSERT INTO preferences(hash,actor,revision,settings,examples) VALUES(?,?,?,?,?)
        ON CONFLICT(hash,actor) DO UPDATE SET revision=excluded.revision,examples=excluded.examples",
        params![r.hash,actor,rev+1,encode(p,schema),json!(data).to_string()])?;
        tx.commit()?;
        Ok(())
    }
    pub fn review(&self, actor: &str) -> Result<Review> {
        let r = self.selected()?.context("请先启用支持策略评测的插件")?;
        ensure!(r.policy);
        let (revision, p, examples) = state(&self.db, &r, actor)?;
        let report = evolution::propose(p, &examples)?;
        if report.passed {
            let tested = || -> Result<()> {
                let package = self.package(&r.hash)?;
                let mut rpc = package.start(Arc::default(), true)?;
                replay(&mut rpc, p, &[])?;
                replay(&mut rpc, report.proposed, &[])
            };
            if tested().is_err() {
                self.record(
                    Some(actor),
                    &r.id,
                    &r.hash,
                    "拒绝候选",
                    "独立进程策略评测不一致",
                )?;
                bail!("独立进程验证失败，保留原策略")
            }
        }
        self.record(
            Some(actor),
            &r.id,
            &r.hash,
            if report.passed {
                "等待人工批准"
            } else {
                "拒绝候选"
            },
            &json!(report).to_string(),
        )?;
        Ok(Review {
            report,
            actor: actor.into(),
            route: r,
            revision,
        })
    }
    pub fn approve(&mut self, review: Review, actor: &str) -> Result<()> {
        ensure!(
            actor == review.actor && review.report.passed,
            "未通过评测或角色变化"
        );
        let r = review.route;
        let _checked = self.package(&r.hash)?;
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        valid_route(&tx, &r)?;
        let (revision, p, examples) = state(&tx, &r, actor)?;
        ensure!(
            revision == review.revision && evolution::propose(p, &examples)? == review.report,
            "候选过期或摘要不一致"
        );
        let schema = tx.query_row(
            "SELECT schema_no FROM builds WHERE hash=?",
            [&r.hash],
            |row| row.get(0),
        )?;
        ensure!(tx.execute("UPDATE preferences SET previous=settings,settings=?,revision=revision+1 WHERE hash=? AND actor=? AND revision=?",params![encode(review.report.proposed,schema),r.hash,actor,revision])?==1);
        tx.execute(
            "INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'策略批准',?,?)",
            params![r.id, r.hash, json!(review.report).to_string(), actor],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn revert(&mut self, actor: &str, forget: bool) -> Result<()> {
        let r = self.selected()?.context("未选择服务")?;
        let tx = self.db.transaction()?;
        let mut draft = None;
        if forget {
            tx.execute("DELETE FROM journal WHERE id=? AND actor=?", [&r.id, actor])?;
            draft = tx
                .query_row(
                    "SELECT key FROM pending WHERE actor=? AND id=?",
                    [actor, &r.id],
                    |q| q.get::<_, String>(0),
                )
                .optional()?;
            tx.execute("DELETE FROM pending WHERE actor=? AND id=?", [actor, &r.id])?;
            practice::forget(&tx, &r.id, actor)?;
            player::forget(&tx, &r.id, actor)?;
            tx.execute("DELETE FROM learned_skills WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",params![actor,r.id])?;
            tx.execute("DELETE FROM release_policy WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
            tx.execute("DELETE FROM personal WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
            tx.execute("DELETE FROM observations WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
            tx.execute("DELETE FROM preferences WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[actor,&r.id])?;
        } else {
            ensure!(tx.execute("UPDATE preferences SET settings=previous,previous=NULL,revision=revision+1 WHERE hash=? AND actor=? AND previous IS NOT NULL",[&r.hash,actor])?==1,"没有上一版策略");
        }
        tx.execute("UPDATE routing SET generation=generation+1", [])?;
        tx.commit()?;
        if let Some(key) = draft {
            candidates::clean(&self.base, &key)?;
        }
        Ok(())
    }
}
pub struct Session {
    store: Store,
    route: Route,
    actor: String,
    process: Process,
    _package: Package,
    practice: Option<practice::Round>,
    trial: Option<(i64, usize)>,
    strategy: String,
    session_key: String,
    finalized: bool,
    stop: Arc<AtomicBool>,
    seq: u64,
    round: u64,
    last_event: u64,
}
impl Session {
    pub fn open(route: Route, actor: String, stop: Arc<AtomicBool>) -> Result<Self> {
        Self::from_store(Store::open()?, route, actor, stop)
    }
    fn from_store(
        mut store: Store,
        route: Route,
        actor: String,
        stop: Arc<AtomicBool>,
    ) -> Result<Self> {
        valid_route(&store.db, &route)?;
        let start = || -> Result<(Package, Process)> {
            let p = store.package(&route.hash)?;
            let rpc = p.start(stop.clone(), false)?;
            Ok((p, rpc))
        };
        let (package, process) = match start() {
            Ok(v) => v,
            Err(e) => {
                if !stop.load(Ordering::Acquire) {
                    store.fault(&route)?;
                }
                return Err(e);
            }
        };
        Ok(Self {
            store,
            route,
            actor,
            process,
            _package: package,
            practice: None,
            trial: None,
            strategy: String::new(),
            session_key: token()?,
            finalized: false,
            stop,
            seq: 0,
            round: 0,
            last_event: 0,
        })
    }
    pub fn pid(&self) -> u32 {
        self.process.pid()
    }
    pub fn request(&mut self, mut p: Value) -> Result<Snapshot> {
        valid_route(&self.store.db, &self.route)?;
        let op = p["op"].as_str().context("缺少操作")?.to_owned();
        if self._package.generated && op == "learn" {
            return candidates::capture(self, p);
        }
        if !self._package.pinned {
            ensure!(
                matches!(
                    op.as_str(),
                    "start"
                        | "pause"
                        | "resume"
                        | "takeover"
                        | "lock"
                        | "scene"
                        | "poll"
                        | "stop"
                        | "correction"
                ),
                "此提供者没有申请该能力"
            );
            p.as_object_mut().unwrap().retain(|k, _| {
                matches!(
                    k.as_str(),
                    "session" | "op" | "game" | "command_id" | "after" | "ack" | "preferred"
                )
            });
        }
        if op == "start" && self.route.policy {
            p["policy"] = json!(state(&self.store.db, &self.route, &self.actor)?.1);
        }
        if op == "start" && self._package.generated {
            (self.strategy, self.trial) =
                research::plan(&self.store.db, &self.route.hash, &self.actor)?;
            p["personal"] = candidates::settings(&self.store.db, &self.strategy, &self.actor)?;
            if self.route.id == "local.race"
                && p["personal"]["weights"][0].as_i64().is_some_and(|x| x > 4)
                && academy::harbor(&self.store.db, &self.route.hash, &self.actor)?
            {
                p["personal"]["weights"][0] = json!(4);
            }
        }
        let mut saved = false;
        if op == "correction" {
            ensure!(self.route.policy);
            let preferred = p["preferred"]
                .as_u64()
                .filter(|n| *n < 5)
                .context("航道无效")? as u8;
            let v = self
                .process
                .call(json!({"op":"feedback","session":p["session"]}))?;
            if !v.is_null() {
                let (scene, _): (Scene, u8) = serde_json::from_value(v)?;
                self.store
                    .correction(&self.route, &self.actor, Feedback { scene, preferred })?;
                saved = true;
            }
            p = json!({"op":"poll","session":p["session"],"after":self.seq,"ack":self.last_event});
        }
        let mut check = || -> Result<(Snapshot, Option<practice::Round>)> {
            let mut raw = self.process.call(p.clone())?;
            let next = if self._package.generated
                && matches!(
                    self.route.id.as_str(),
                    "local.maze"
                        | "local.strike"
                        | "local.ink"
                        | "local.race"
                        | "local.fruit"
                        | "local.arena"
                        | "local.cube"
                        | "local.paper"
                ) {
                practice::Round::parse(&raw["experience"])
            } else {
                None
            };
            if self._package.generated
                && let Some(obj) = raw.as_object_mut()
            {
                obj.remove("experience");
            }
            let mut v: Snapshot = serde_json::from_value(raw)?;
            ensure!(
                p["session"] == v.session
                    && v.round > 0
                    && v.round >= self.round
                    && v.seq > self.seq,
                "会话或快照倒退"
            );
            ensure!(
                v.target.is_none_or(|(_, m)| m.valid())
                    && v.phase.len() <= 48
                    && [&v.callout, &v.notice, &v.lesson]
                        .iter()
                        .all(|x| x.as_ref().is_none_or(|s| s.len() <= 32768))
            );
            ensure!(
                self._package.pinned
                    || (v.stats.is_none() && v.lease.is_none() && !v.training && !v.seeded)
            );
            if let Some((id, _)) = v.outcome {
                ensure!(v.ended && id > 0 && id <= self.last_event + 1);
            }
            if op == "correction" {
                v.notice = Some(
                    if saved {
                        "已记录纠正。可在服务管理中离线比较策略。"
                    } else {
                        "请先完成一次自动配合再纠正。"
                    }
                    .into(),
                );
            }
            Ok((v, next))
        };
        let result = check();
        valid_route(&self.store.db, &self.route)?;
        match result {
            Ok((v, next)) => {
                if self.round > 0 && v.round > self.round {
                    self.finish_play()?;
                    self.session_key = token()?;
                    self.finalized = false;
                }
                if !self.finalized && next.is_some() {
                    self.practice = next
                }
                if !self.finalized && (!v.open || v.ended) {
                    self.finish_play()?;
                    self.finalized = true;
                }
                self.seq = v.seq;
                self.round = v.round;
                if let Some((id, _)) = v.outcome {
                    self.last_event = self.last_event.max(id);
                }
                Ok(v)
            }
            Err(e) => {
                if !self.stop.load(Ordering::Acquire) {
                    self.store.fault(&self.route)?;
                }
                Err(e)
            }
        }
    }
}

#[cfg(test)]
#[path = "depot_qa.rs"]
mod acceptance;
