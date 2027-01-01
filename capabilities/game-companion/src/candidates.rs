//! Offline proposal queue. Only the UI approval handler can publish a reviewed artifact.
use super::*;
use crate::policy_lab::{Case, Curriculum, Program, Report as Score};
use serde::{Deserialize, Serialize};

#[cfg(test)]
#[path = "archive_qa.rs"]
pub(super) mod archive;
#[path = "runtime_upgrade.rs"]
mod runtime_upgrade;

fn pins() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    include_str!(concat!(env!("OUT_DIR"), "/kit-pins.txt"))
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some((parts.next()?, parts.next()?, parts.next()?))
        })
}
pub fn kits() -> Vec<&'static str> {
    pins().map(|p| p.0).collect()
}
fn pin(id: &str) -> Result<(&'static str, &'static str)> {
    let (_, code, kit) = pins().find(|p| p.0 == id).context("未知游戏模板")?;
    Ok((code, kit))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kit {
    id: String,
    name: String,
    game: String,
    goal: String,
    bonus: usize,
    data: Curriculum,
    #[serde(default)]
    source: Option<Value>,
    #[serde(default)]
    donor: Option<String>,
}
#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Ranker {
    program: Program,
    base: Program,
    features: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    adapter: Option<Value>,
}
fn manifest(id: &str, v: &str, r: &Ranker) -> Value {
    json!({"manifest_version":1,"id":id,"version":v,"target":"x86_64-pc-windows-msvc",
      "entry":"game-runtime.exe","args":["--stdio"],"protocol":{"min":1,"max":1},
      "provides":[{"name":"game.session","major":1,"method":"game.request"},{"name":"game.policy","major":2,"method":"game.request"}],
      "requires":[],"permissions":["game.window","presentation.suggest"],"activation":"on_demand","state_schema":1,"ranker":r})
}
pub(super) fn validate(m: &Value, id: &str, v: &str, code: &str) -> Result<()> {
    let current = pin(id)?;
    let legacy = include_str!("kit-legacy.txt")
        .lines()
        .any(|line| line.split_whitespace().eq([id, code, current.1]));
    ensure!(code == current.0 || legacy, "游戏运行时指纹不匹配");
    let r: Ranker = serde_json::from_value(m["ranker"].clone())?;
    r.program.validate(r.features.len())?;
    r.base.validate(r.features.len())?;
    ensure!(&manifest(id, v, &r) == m, "候选声明了额外权限或能力");
    Ok(())
}
fn check(rpc: &mut Process, r: &Ranker, cases: Vec<Vec<Vec<i16>>>) -> Result<()> {
    let expected = cases
        .iter()
        .map(|a| [r.program.choose(a), r.base.choose(a), 0])
        .collect::<Vec<_>>();
    let got = rpc.call(json!({"op":"rank","actions":cases}))?;
    ensure!(got == json!(expected), "回放结果不一致");
    Ok(())
}
pub(super) fn smoke(p: &Package, rpc: &mut Process) -> Result<()> {
    let r: Ranker = serde_json::from_value(p.manifest["ranker"].clone())?;
    check(
        rpc,
        &r,
        vec![vec![vec![0; r.features.len()], vec![1; r.features.len()]]],
    )
}
pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS release_policy(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,version TEXT,PRIMARY KEY(hash,actor));
        CREATE TABLE IF NOT EXISTS learned_skills(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,skill TEXT,weight INTEGER,proof TEXT,PRIMARY KEY(hash,actor,skill));
        CREATE TABLE IF NOT EXISTS pending(key TEXT PRIMARY KEY,id TEXT,actor TEXT,ticket TEXT,UNIQUE(id,actor));
        CREATE TABLE IF NOT EXISTS personal(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,program TEXT,PRIMARY KEY(hash,actor));
        CREATE TABLE IF NOT EXISTS observations(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,sample TEXT,revision TEXT,PRIMARY KEY(hash,actor));")?;
    Ok(())
}
pub(super) fn settings(db: &Connection, h: &str, actor: &str) -> Result<Value> {
    let v: Option<String> = db
        .query_row(
            "SELECT program FROM personal WHERE hash=? AND actor=?",
            [h, actor],
            |r| r.get(0),
        )
        .optional()?;
    Ok(serde_json::from_str(v.as_deref().unwrap_or("null"))?)
}
pub(super) fn capture(s: &mut Session, mut p: Value) -> Result<Snapshot> {
    let v = s
        .process
        .call(json!({"op":"feedback","session":p["session"]}))?;
    let saved = if v.is_null() {
        false
    } else {
        let c: Case = serde_json::from_value(v)?;
        c.validate(
            s._package.manifest["ranker"]["features"]
                .as_array()
                .context("特征")?
                .len(),
        )?;
        let tx = s.store.db.transaction()?;
        valid_route(&tx, &s.route)?;
        ensure!(
            s.trial.is_none()
                && s.strategy == s.route.hash
                && library::source(&tx, &s.route.hash, &s.actor)? == s.route.hash,
            "历史策略试玩不写入当前版本纠正"
        );
        tx.execute(
            "INSERT OR REPLACE INTO observations VALUES(?,?,?,?)",
            params![
                s.route.hash,
                s.actor,
                json!([c, p["reverse"] == true]).to_string(),
                token()?
            ],
        )?;
        tx.commit()?;
        true
    };
    p["op"] = json!("scene");
    let mut snap = s.request(p)?;
    snap.notice = Some(
        if saved {
            "已记录纠正。结束对局后可生成改进候选。"
        } else {
            "请先让搭档完成一次自动配合再纠正。"
        }
        .to_owned(),
    );
    Ok(snap)
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Ticket {
    key: String,
    id: String,
    actor: String,
    prior: Option<String>,
    generation: i64,
    revision: Option<String>,
    digest: String,
    version: String,
    score: Score,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    development: Option<Value>,
    name: String,
}
impl Ticket {
    fn runtime_only(&self) -> bool {
        self.development
            .as_ref()
            .is_some_and(|d| d["kind"] == "runtime")
    }
    pub fn summary(&self) -> String {
        if self.runtime_only() {
            let d = self.development.as_ref().unwrap();
            return format!(
                "{} {} · 仅升级游戏运行时\n运行时 {} → {}\n策略 {} 保持不变 · 保留各角色学习记录\n实机回放通过 · 允许回退\nSHA-256 {}",
                self.name,
                self.version,
                d["from"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(12)
                    .collect::<String>(),
                d["to"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(12)
                    .collect::<String>(),
                d["policy"].as_str().unwrap_or(""),
                self.digest
            );
        }
        let r = &self.score;
        let mut build = String::new();
        if let Some(d) = &self.development {
            let orbit = d["family"] == "orbit";
            let target = if d["family"] == "table" {
                " 分，原引擎弹球实测"
            } else if d["family"] == "cube" {
                " 步还原，原引擎盘面校验"
            } else if d["family"] == "arena" {
                " 分，原引擎训练场"
            } else if d["family"] == "blade" {
                " 分，原引擎挥刀验证"
            } else if d["family"] == "race" {
                " 赛程，原引擎试驾"
            } else if d["family"] == "grid" {
                " 个路点，真实物理验证"
            } else if d["family"] == "shooter" {
                " 分，真实试飞"
            } else if d["family"] == "pinball" {
                " 分，真实弹球验证"
            } else if orbit {
                " 道门零碰撞"
            } else {
                " 步通关"
            };
            build = format!(
                "{} · {} → TypeScript {} 编译通过 · {}{target}\n",
                d["origin"].as_str().unwrap_or_default(),
                d["controller"].as_str().unwrap_or_default(),
                d["compiler"].as_str().unwrap_or_default(),
                d["moves"]
            );
            if d["family"] == "table" {
                build += &format!(
                    "双挡板预测 · {} / 12 组提分 · 实机挥板 {} 次 · 剩球 {}\n",
                    d["calibration"]["wins"], d["validation"]["flips"], d["validation"]["total"]
                );
            } else if d["family"] == "cube" {
                let c = &d["calibration"];
                build += &format!(
                    "12 个转层算子 · {} 个投影状态 · {} / 12 组提升\n实机还原 {} / 3 · {} 次转动校验\n",
                    c["patterns"], c["wins"], d["validation"]["total"], d["validation"]["checks"]
                );
            } else if d["family"] == "arena" {
                let c = &d["calibration"];
                build += &format!(
                    "{}型 · 预判式 {} · {} / 8 组提分 · 旧场景 {} 组\n{} · 主角命中 {} · 生命 {}\n队友命中 {} · 击败 {} · 生命 {}\n",
                    academy::label(c["persona"].as_i64().unwrap_or(1) as i32),
                    c["ast"],
                    c["wins"],
                    c["guard"].as_array().map_or(0, Vec::len),
                    if c["accepted"] == true {
                        "采纳迁移"
                    } else if c["warm"].is_object() {
                        "迁移无优势，保留独立训练"
                    } else {
                        "独立训练"
                    },
                    d["validation"]["hits"],
                    d["validation"]["total"],
                    d["validation"]["allyHits"],
                    d["validation"]["allyKills"],
                    d["validation"]["allyHealth"]
                );
                if let Some(rows) = c["team"].as_array() {
                    let change = |row: &Value, key: &str| {
                        row["after"][key]
                            .as_i64()
                            .unwrap_or_default()
                            .saturating_sub(row["before"][key].as_i64().unwrap_or_default())
                    };
                    let losses = rows.iter().filter(|r| change(r, "reward") < 0).count();
                    let hp = rows.iter().filter(|r| change(r, "health") < 0).count();
                    let worst = rows
                        .iter()
                        .map(|r| change(r, "reward"))
                        .min()
                        .unwrap_or_default()
                        .min(0);
                    build += &format!(
                        "独立队友 {} 组 · 收益下降 {losses} 组 · 最差变化 {worst} · 主角掉血增加 {hp} 组\n",
                        rows.len()
                    );
                }
            } else if d["family"] == "blade" {
                let c = &d["calibration"];
                build += &format!(
                    "{} · {} / 10 组提分 · 连切 {} · 误碰 {} · {}\n",
                    academy::label(c["persona"].as_i64().unwrap_or(1) as i32),
                    c["wins"],
                    d["validation"]["chains"],
                    d["validation"]["bombs"],
                    if c["accepted"] == true {
                        "采用急弯提前量"
                    } else {
                        "未使用迁移"
                    }
                );
            } else if d["calibration"]["stage"] == "reactor" {
                let c = &d["calibration"];
                build += &format!(
                    "反应堆回廊 · {} · {}\n制动模型 {} / {} · 8 组保留起点满耐久完赛 · 试驾制动 {} 步\n",
                    academy::label(c["persona"].as_i64().unwrap_or(1) as i32),
                    c["cause"],
                    c["rate"],
                    c["decel"],
                    d["validation"]["brakes"]
                );
            } else if d["family"] == "race" {
                let c = &d["calibration"];
                build += &format!(
                    "{} · 保留路段 {} / 10 提速，撞墙 {} · 耐久 {}\n",
                    c["cause"], c["wins"], d["validation"]["hits"], d["validation"]["total"]
                );
            }
            if orbit {
                build += &format!(
                    "自动修复 {} 次 · {} · 原引擎 {} 帧\n",
                    d["repairs"].as_array().map_or(0, Vec::len),
                    if d["calibration"]["repaired"] == true {
                        "已校正反向控制"
                    } else {
                        "转向验证通过"
                    },
                    d["frames"]
                );
            }
            if d["world"] == 1
                && d["family"] != "race"
                && d["family"] != "blade"
                && d["family"] != "arena"
                && d["family"] != "cube"
                && d["family"] != "table"
            {
                build += &format!(
                    "世界模型 v1 · {} 个字段修复 · {} · 实测 {} 秒\n",
                    d["repairs"].as_array().map_or(0, Vec::len),
                    if d["assisted"] == true {
                        "Codex 提案已重编译验证"
                    } else {
                        "本地语法树修复"
                    },
                    d["validation"]["seconds"]
                );
            }
            if d["family"] != "race"
                && d["family"] != "blade"
                && d["family"] != "arena"
                && d["family"] != "cube"
                && d["family"] != "table"
                && let Some(n) = d["practice"]["sessions"].as_u64()
            {
                build += &format!(
                    "多局复盘 · {} 局 · 支持提前 {} / 反向 {} · 受击 {}\n",
                    n,
                    d["practice"]["positive"],
                    d["practice"]["negative"],
                    d["practice"]["damage"]
                );
            }
            if d["family"] == "pinball" {
                build += &format!(
                    "比较 {} 个轨迹程序 · 挥板 {} 次 · 回弹 {} 次\n",
                    d["programs"].as_array().map_or(0, Vec::len),
                    d["validation"]["flips"],
                    d["validation"]["returns"]
                );
            }
            let t = &d["transfer"];
            if !t.is_null() {
                build += &format!(
                    "{} · {} · 保留集冷启动 {} / 迁移 {} · 搜索 {} / {} 次\n",
                    d["from"].as_str().unwrap_or_default(),
                    if t["accepted"] == true {
                        "采用迁移"
                    } else {
                        "保留冷启动"
                    },
                    t["cold"]["held_before"],
                    t["zero_hold"],
                    t["cold"]["tried"],
                    t["warm"]["tried"].as_u64().unwrap_or(0)
                );
            }
        }
        format!(
            "{} {} · {}\n{build}搜索 {} 次，训练集 {} 局面，得分 {} → {}\n保留集 {} 局面，得分 {} → {}，越过退步阈值 {}。三模式回放与游戏实测通过。\n权重 {:?} · 权限仅游戏窗口与动作建议\nSHA-256 {}\n游戏运行时由发行版指纹校验。策略参数仅使用有界整数。",
            self.name,
            self.version,
            self.id,
            r.tried,
            r.train,
            r.before,
            r.after,
            r.hold,
            r.held_before,
            r.held_after,
            r.regressions,
            r.program.weights,
            self.digest
        )
    }
    pub fn matches_actor(&self, actor: &str) -> bool {
        self.actor == actor
    }
}
fn current(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT current FROM providers WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?)
}
fn valid(db: &Connection, t: &Ticket) -> Result<()> {
    ensure!(
        current(db, &t.id)? == t.prior
            && db.query_row("SELECT generation FROM routing", [], |r| r.get::<_, i64>(0))?
                == t.generation,
        "候选已过期，请重新生成"
    );
    if !t.runtime_only() && t.id == "local.cube" {
        ensure!(
            t.development
                .as_ref()
                .is_some_and(|d| d["calibration"]["stage"] == "expedition"),
            "请使用新版魔方重新评估"
        );
    }
    if !t.runtime_only() && t.id == "local.arena" {
        ensure!(
            t.development
                .as_ref()
                .is_some_and(|d| d["calibration"]["teamVersion"] == 2),
            "请重新评估队友保护条件"
        );
    }
    if t.runtime_only() {
        ensure!(
            t.prior.is_some() && t.development.as_ref().unwrap()["to"] == pin(&t.id)?.0,
            "运行时已更新"
        );
        return Ok(());
    }
    if let Some(d) = &t.development {
        if library::supported(&t.id) {
            ensure!(
                d["feedbackRevision"].as_i64().unwrap_or_default()
                    == player::revision(db, &t.id, &t.actor)?,
                "玩家反馈已更新，请重新评测"
            );
            if let Some(h) = &t.prior {
                ensure!(!research::running(db, h, &t.actor)?, "正在对照");
                if d["feedbackRevision"].is_number() {
                    let mut fresh = d["context"].clone();
                    let style = if t.id == "local.arena" {
                        player::arena_style(db, h, &t.actor)?
                    } else {
                        academy::training_style(db, h, &t.actor)?
                    };
                    fresh["signal"]["weights"][2] = json!(style);
                    adaptive::personalize(db, &t.id, h, &t.actor, &mut fresh)?;
                    ensure!(fresh == d["context"], "训练画像已更新");
                }
                ensure!(library::source(db, h, &t.actor)? == *h, "已固定历史策略");
            }
        }
        training::check_source(db, &t.actor, d)?;
    }
    if let Some(h) = &t.prior {
        let rev = db
            .query_row(
                "SELECT revision FROM observations WHERE hash=? AND actor=?",
                [h, &t.actor],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let rev = if rev.is_none()
            && t.revision
                .as_deref()
                .is_some_and(|v| v.starts_with("auto-"))
        {
            practice::current_revision(db, h, &t.actor)?
        } else {
            rev
        };
        ensure!(rev == t.revision && rev.is_some(), "复盘或纠正记录已变化");
    }
    Ok(())
}
pub(super) fn commit(tx: &Connection, t: &Ticket) -> Result<()> {
    valid(tx, t)?;
    ensure!(
        tx.execute(
            "DELETE FROM pending WHERE key=? AND ticket=?",
            params![t.key, serde_json::to_string(t)?]
        )? == 1,
        "审批已失效"
    );
    practice::migrate(tx, &t.digest, t.prior.as_deref())?;
    if t.runtime_only() {
        return runtime_upgrade::migrate(tx, t);
    }
    runtime_upgrade::policy_revision(tx, t)?;
    if let Some(h) = &t.prior
        && library::supported(&t.id)
    {
        // Updating a different actor's controller must not unlock an existing pin.
        runtime_upgrade::carry_pins(tx, h, &t.digest)?;
    }
    tx.execute("DELETE FROM learned_skills WHERE hash=?", [&t.digest])?;
    if let Some(old) = &t.prior {
        tx.execute("INSERT INTO learned_skills SELECT ?,actor,skill,weight,proof FROM learned_skills WHERE hash=? AND actor<>?",params![t.digest,old,t.actor])?;
    }
    if let Some(d) = &t.development
        && d["world"] == 1
    {
        ensure!(t.score.passed && t.score.regressions == 0 && d["validation"].is_object());
        growth::result(tx, &t.digest, &t.actor, d, t.prior.is_some())?;
        training::publish(tx, &t.digest, t.prior.as_deref(), &t.actor, d)?;
        let skills = if d["family"] == "table" {
            vec![("serve", 1), ("intercept", t.score.program.weights[1])]
        } else if d["family"] == "cube" {
            let w = &t.score.program.weights;
            vec![
                ("permutation", 12),
                ("inverse", w[1]),
                (
                    "frontier",
                    if w[0] == 12 {
                        14
                    } else if w[0] > 3 {
                        w[0]
                    } else {
                        w[0] + w[1]
                    },
                ),
            ]
        } else if d["family"] == "arena" {
            vec![
                ("sight", 1),
                ("navigation", 1),
                ("wingman", 1),
                ("rhythm", t.score.program.weights[0]),
                ("tracking", i16::from(t.score.program.weights[0] > 1)),
            ]
        } else if d["family"] == "blade" {
            vec![
                ("sweep", t.score.program.weights[0]),
                ("tempo", t.score.program.weights[1]),
                ("anticipate", t.score.program.weights[2]),
            ]
        } else if d["family"] == "race" {
            vec![
                ("center", t.score.program.weights[0].min(4)),
                ("corner_brake", (t.score.program.weights[0] - 4).max(0)),
                ("pace", t.score.program.weights[1]),
                ("preview", t.score.program.weights[2]),
            ]
        } else {
            vec![
                ("safe_pass", t.score.program.weights[0]),
                (
                    if d["family"] == "grid" {
                        "early_brake"
                    } else if d["family"] == "pinball" {
                        "early_flip"
                    } else {
                        "lead"
                    },
                    t.score.program.weights[1],
                ),
            ]
        };
        for (skill, w) in skills {
            if w != 0 {
                tx.execute(
                    "INSERT INTO learned_skills VALUES(?,?,?,?,?)",
                    params![t.digest, t.actor, skill, w, d["validation"].to_string()],
                )?;
            }
        }
    }
    tx.execute("DELETE FROM personal WHERE hash=?", [&t.digest])?;
    tx.execute("DELETE FROM observations WHERE hash=?", [&t.digest])?;
    if let Some(old) = &t.prior {
        tx.execute(
            "INSERT INTO personal SELECT ?,actor,program FROM personal WHERE hash=?",
            [&t.digest, old],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO personal VALUES(?,?,?)",
            params![t.digest, t.actor, json!(t.score.program).to_string()],
        )?;
        if library::supported(&t.id)
            && research::enabled(tx, &t.id, &t.actor)?
            && settings(tx, old, &t.actor)? != json!(t.score.program)
        {
            research::arm(tx, &t.digest, old, &t.actor)?;
        }
    }
    Ok(())
}
pub(super) fn clean(base: &Path, key: &str) -> Result<()> {
    ensure!(key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()));
    let dir = base.join(format!("draft-{key}"));
    if dir.try_exists()? {
        regular(&dir, true)?;
        for f in ["plugin.json", "game-runtime.exe"] {
            let path = dir.join(f);
            if path.try_exists()? {
                regular(&path, false)?;
                fs::remove_file(path)?;
            }
        }
        fs::remove_dir(dir)?;
    }
    Ok(())
}
pub(super) fn forget(tx: &Connection, id: &str) -> Result<Vec<String>> {
    let rows = tx
        .prepare("SELECT key FROM pending WHERE id=?")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM pending WHERE id=?", [id])?;
    Ok(rows)
}
fn load(root: &Path, id: &str) -> Result<Kit> {
    let (_, digest) = pin(id)?;
    let dir = crate::adapters::kit_dir(root, id)?;
    regular(&dir, true)?;
    let raw = read(&dir.join("kit.json"), 256 * 1024)?;
    ensure!(
        format!("{:x}", Sha256::digest(&raw)) == digest,
        "模板指纹无效"
    );
    let k: Kit = serde_json::from_slice(&raw)?;
    if k.source.is_none() {
        k.data.validate()?;
        ensure!(k.bonus < k.data.features.len());
    }
    ensure!(k.id == id);
    Ok(k)
}
// Only read the pinned slice. An existing but different checkout must not silently
// fall back to the release snapshot or execute its own build hooks.
fn inputs(root: &Path, k: &Kit) -> Result<(Value, String)> {
    let mut source = k.source.clone().context("缺少源码")?;
    let checkout = if let Some(p) = std::env::var_os("HAIYUE_GAMES_ROOT") {
        PathBuf::from(p).join("games").join(&k.game)
    } else {
        // Only recognize the exact monorepo layout. Installed archives keep the
        // previous sibling lookup and fall back to their pinned snapshot.
        if !root.try_exists()? {
            return Ok((source, "发行源码快照".into()));
        }
        let here = root.canonicalize()?;
        let base = here.ancestors().nth(3);
        let workspace = match base {
            Some(path)
                if path.ends_with("capabilities")
                    && here.ends_with("game-companion/dist/game-kits") =>
            {
                path.parent().and_then(Path::parent)
            }
            other => other,
        };
        let Some(dir) = workspace.map(|p| p.join("Games/games").join(&k.game)) else {
            return Ok((source, "发行源码快照".into()));
        };
        if !dir.try_exists()? {
            return Ok((source, "发行源码快照".into()));
        }
        dir
    };
    regular(&checkout, true)?;
    for (key, value) in source["files"].as_object_mut().context("源码清单")? {
        let mut path = checkout.clone();
        for seg in key.split('/') {
            ensure!(!seg.is_empty() && !matches!(seg, "." | "..") && !seg.contains(['\\', ':']));
            path.push(seg);
            regular(&path, path != checkout.join(key))?;
        }
        let raw = String::from_utf8(read(&path, 220 * 1024)?)?.replace("\r\n", "\n");
        ensure!(
            value.as_str() == Some(raw.as_str()),
            "源码已变更，请重新审核游戏包 {key}"
        );
        *value = json!(raw);
    }
    Ok((source, "Games 工作区源码".into()))
}
type Repair = fn(&Value) -> Result<Value>;
fn compile(
    root: &Path,
    k: &mut Kit,
    repair: Option<Repair>,
    race: Value,
) -> Result<(Value, Value)> {
    let (source, origin) = inputs(root, k)?;
    let exe = crate::adapters::kit_dir(root, &k.id)?.join("game-runtime.exe");
    regular(&exe, false)?;
    let mut file = File::options().read(true).share_mode(1).open(&exe)?;
    ensure!(file.metadata()?.len() < 240 << 20);
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == pin(&k.id)?.0,
        "编译服务指纹不匹配"
    );
    let mut cmd = Command::new(exe.canonicalize()?);
    cmd.args(["--stdio", "--source-build"]);
    let mut rpc = Process::connect(
        cmd,
        &crate::protocol::compiler_manifest(),
        true,
        Arc::default(),
    )?;
    let mut build = json!({"op":"craft","source":source});
    if !race.is_null() {
        build["race"] = race;
    }
    let result = rpc.call(build)?;
    k.data = serde_json::from_value(result["data"].clone())?;
    k.data.validate()?;
    let a = &result["artifact"];
    ensure!(k.bonus < k.data.features.len() && a["diagnostics"] == 0 && a["js"].is_string());
    let mut formula = Value::Null;
    let assisted = if let Some(ask) = repair {
        ensure!(a["graph"]["world"] == 1, "当前游戏不支持字段修复");
        let members = a["graph"]["evidence"].as_object().context("evidence")?;
        let mut names: Vec<&str> = members
            .values()
            .filter_map(|v| v["name"].as_str())
            .collect();
        names.sort();
        let diag = json!({"family":a["graph"]["family"],"TS2339":members.keys().collect::<Vec<_>>(),"available":names});
        let patch = ask(&diag)?;
        let ink = a["graph"]["family"] == "pinball";
        if ink {
            for key in ["predictX", "predictY"] {
                ensure!(
                    patch[key].as_str().is_some_and(|s| s.len() <= 96),
                    "缺少预测公式"
                )
            }
            formula = json!({"x":patch["predictX"],"y":patch["predictY"]});
        }
        ensure!(
            patch
                .as_object()
                .is_some_and(|o| o.len() == members.len() + if ink { 2 } else { 0 })
                && members.iter().all(|(k, v)| patch[k] == v["name"]),
            "字段提案不匹配已审核接口"
        );
        let proof = rpc.call(json!({"op":"repair","source":source,"patch":patch}))?;
        ensure!(
            proof["diagnostics"] == 0
                && proof["js"] == a["js"]
                && proof["source"] == a["source"]
                && proof["repairs"] == json!([]),
            "修复复编译不一致"
        );
        true
    } else {
        false
    };
    Ok((
        a.clone(),
        json!({"formula":formula,"programs":a["graph"]["programs"],"world":a["graph"]["world"],"assisted":assisted,"origin":origin,"controller":a["graph"]["controller"],"compiler":a["compiler"],"family":a["graph"]["family"],"repairs":a["repairs"],"calibration":result["calibration"],
        "source_sha256":format!("{:x}",Sha256::digest(serde_json::to_vec(&source)?))}),
    ))
}
enum Request<'a> {
    Manual,
    Automatic(Option<&'a training::Job>),
}
impl Store {
    #[allow(dead_code)]
    pub fn learned_skills(&self, actor: &str) -> Result<Vec<String>> {
        let mut q=self.db.prepare("SELECT b.provider,b.version,s.skill,s.weight FROM learned_skills s JOIN builds b ON b.hash=s.hash JOIN providers p ON p.current=b.hash WHERE s.actor=? AND b.bad=0 ORDER BY b.provider,s.skill")?;
        Ok(q.query_map([actor], |r| {
            let skill = r.get::<_, String>(2)?;
            let label = match skill.as_str() {
                "safe_pass" => "安全优先",
                "center" => "赛道居中",
                "corner_brake" => "急弯制动",
                "sweep" => "滑动拦截",
                "sight" => "视野搜索",
                "rhythm" => "响应节奏",
                "tracking" => "动态跟踪",
                "navigation" => "空间导航",
                "serve" => "发球",
                "intercept" => "落点预测",
                "wingman" => "独立队友",
                "permutation" => "转层算子",
                "inverse" => "逆向组合",
                "frontier" => "搜索深度",
                "tempo" => "连切时机",
                "anticipate" => "提前判断",
                "preview" => "弯道前视",
                "pace" => "巡航提速",
                "early_brake" => "提前制动",
                "lead" => "预判瞄准",
                "early_flip" => "提前挥板",
                _ => "未知",
            };
            Ok(format!(
                "{} {} · {} ({})",
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                label,
                r.get::<_, i16>(3)?
            ))
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn kit_names(&self, root: &Path) -> Vec<(String, String, String)> {
        kits()
            .into_iter()
            .filter_map(|id| load(root, id).ok().map(|k| (k.id, k.name, k.goal)))
            .collect()
    }
    pub fn pending(&self, id: &str, actor: &str) -> Result<Option<Ticket>> {
        let v: Option<String> = self
            .db
            .query_row(
                "SELECT ticket FROM pending WHERE id=? AND actor=?",
                [id, actor],
                |r| r.get(0),
            )
            .optional()?;
        let Some(raw) = v else { return Ok(None) };
        let t: Ticket = serde_json::from_str(&raw)?;
        ensure!(t.actor == actor && t.id == id, "待审归属不一致");
        if valid(&self.db, &t).is_ok() {
            return Ok(Some(t));
        }
        let tx = self.db.unchecked_transaction()?;
        if let Err(err) = valid(&tx, &t) {
            if err.downcast_ref::<rusqlite::Error>().is_some() {
                return Err(err);
            }
            if tx.execute(
                "DELETE FROM pending WHERE key=? AND ticket=?",
                params![t.key, raw],
            )? == 1
            {
                if let Some(h) = current(&tx, id)? {
                    tx.execute(
                        "DELETE FROM cheers WHERE hash=? AND actor=? AND kind=1",
                        [&h, actor],
                    )?;
                    tx.execute("UPDATE study SET due=unixepoch(),lease=0,revision=(SELECT 'auto-' || max(n) FROM practice p WHERE p.hash=study.hash AND p.origin=p.hash AND p.actor=study.actor) WHERE hash=? AND actor=? AND EXISTS(SELECT 1 FROM autolearn WHERE actor=? AND provider=?)",params![h,actor,actor,id])?;
                }
                tx.commit()?;
                clean(&self.base, &t.key)?;
            }
            return Ok(None);
        }
        Ok(Some(t))
    }
    pub fn discard(&mut self, id: &str, actor: &str) -> Result<()> {
        let t = self.pending(id, actor)?.context("当前角色没有待审候选")?;
        self.db
            .execute("DELETE FROM pending WHERE key=?", [&t.key])?;
        clean(&self.base, &t.key)
    }
    #[cfg(test)]
    pub fn submit(&mut self, root: &Path, id: &str, actor: &str) -> Result<Ticket> {
        self.submit_with(root, id, actor, None)
    }
    pub fn submit_with(
        &mut self,
        root: &Path,
        id: &str,
        actor: &str,
        repair: Option<Repair>,
    ) -> Result<Ticket> {
        let key = token()?;
        let result = self.synthesize(root, id, actor, &key, repair, Request::Manual);
        if let Err(e) = &result {
            let _ = clean(&self.base, &key);
            let _ = self.record(Some(actor), id, "", "候选未提交", &format!("{e:#}"));
        }
        result
    }
    pub(super) fn auto_propose(
        &mut self,
        root: &Path,
        id: &str,
        actor: &str,
        job: Option<&training::Job>,
    ) -> Result<Ticket> {
        practice::check_auto(self, id, actor)?;
        let key = token()?;
        let result = self.synthesize(root, id, actor, &key, None, Request::Automatic(job));
        if result.is_err() {
            let _ = clean(&self.base, &key);
        }
        result
    }
    fn synthesize(
        &mut self,
        root: &Path,
        id: &str,
        actor: &str,
        key: &str,
        repair: Option<Repair>,
        request: Request<'_>,
    ) -> Result<Ticket> {
        let automatic = matches!(request, Request::Automatic(_));
        let job = match request {
            Request::Automatic(j) => j,
            _ => None,
        };
        let mut kit = load(root, id)?;
        let generation = self
            .db
            .query_row("SELECT generation FROM routing", [], |r| r.get(0))?;
        let prior = current(&self.db, id)?;
        ensure!(!automatic || prior.is_some(), "插件已卸载");
        if let Some(h) = &prior
            && matches!(id, "local.arena" | "local.cube" | "local.paper")
        {
            let old = self.package(h)?;
            if runtime_upgrade::needs_upgrade(&old)? {
                ensure!(!automatic, "请先审核新运行时，再继续训练");
                return runtime_upgrade::prepare(self, root, &mut kit, old, actor, key, generation);
            }
        }
        let feedback = if library::supported(id) {
            if let Some(h) = prior.as_deref() {
                ensure!(!research::running(&self.db, h, actor)?, "对照期间暂停研究");
                ensure!(
                    library::source(&self.db, h, actor)? == h,
                    "请先解除历史策略固定"
                );
                ensure!(
                    !automatic || !player::paused(&self.db, h, actor)?,
                    "连续好评，暂不自动调整"
                );
            }
            Some(player::revision(&self.db, id, actor)?)
        } else {
            None
        };
        let (adapter, mut development) = if kit.source.is_some() {
            let race = if matches!(
                id,
                "local.race" | "local.fruit" | "local.arena" | "local.cube" | "local.paper"
            ) {
                academy::options(self, prior.as_deref(), actor, id)?
            } else {
                Value::Null
            };
            if automatic
                && matches!(
                    id,
                    "local.race" | "local.fruit" | "local.arena" | "local.cube" | "local.paper"
                )
                && let Some(h) = &prior
            {
                ensure!(
                    !racing::already_failed(&self.db, h, actor, &race)?,
                    "相同的策略与失误类型已验证无收益，等待新信号"
                );
            }
            let (a, mut d) = compile(root, &mut kit, repair, race.clone())?;
            if !race.is_null() {
                d["context"] = race.clone();
            }
            if !race.is_null() {
                ensure!(
                    race == academy::options(self, prior.as_deref(), actor, id)?,
                    "试驾条件已变化"
                );
            }
            (Some(a), Some(d))
        } else {
            (None, None)
        };
        let mut revision = None;
        let mut initial = None;
        let mut version_name = "1.0.0".to_string();
        let mut current_policy = Program {
            weights: vec![0; kit.data.features.len()],
        };
        if let Some(h) = &prior {
            let p = self.package(h)?;
            let ranker: Ranker = serde_json::from_value(p.manifest["ranker"].clone())?;
            ensure!(ranker.features == kit.data.features);
            let v = library::highest(&self.db, id, version(&p.version)?, false)?;
            version_name = format!("{}.{}.0", v[0], v[1].checked_add(1).context("版本溢出")?);
            let manual: Option<(String, String)> = self
                .db
                .query_row(
                    "SELECT sample,revision FROM observations WHERE hash=? AND actor=?",
                    [h, actor],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (rows, reverse) = if let Some((sample, rev)) = manual {
                ensure!(!automatic, "优先采用手动纠正");
                revision = Some(rev);
                let (row, reverse): (Case, bool) = serde_json::from_str(&sample)?;
                (vec![row], reverse)
            } else if let Some(d) = &mut development
                && d["world"] == 1
            {
                let result = practice::lesson(&self.db, h, actor)?;
                revision = Some(result.revision);
                d["practice"] = result.proof;
                (result.rows, result.reverse)
            } else {
                bail!("请先在游戏中记录一次配合偏好")
            };
            if !matches!(
                id,
                "local.race" | "local.fruit" | "local.arena" | "local.cube" | "local.paper"
            ) {
                for observation in rows {
                    observation.validate(kit.data.features.len())?;
                    kit.data.hold.retain(|c| c.actions != observation.actions);
                    kit.data.train.retain(|c| c.actions != observation.actions);
                    kit.data.train.push(observation);
                }
                for c in kit.data.train.iter_mut().chain(&mut kit.data.hold) {
                    for (a, w) in c.actions.iter().zip(&mut c.reward) {
                        *w = w
                            .checked_add(if reverse { -a[kit.bonus] } else { a[kit.bonus] })
                            .context("奖励越界")?;
                    }
                }
            }
            current_policy =
                serde_json::from_value::<Option<Program>>(settings(&self.db, h, actor)?)?
                    .unwrap_or(ranker.base.clone());
            initial = Some(ranker.base);
        }
        let score = if matches!(
            id,
            "local.race" | "local.fruit" | "local.arena" | "local.cube" | "local.paper"
        ) {
            let d = development.as_ref().context("赛道证据")?;
            ensure!(
                d["family"]
                    == match id {
                        "local.race" => "race",
                        "local.arena" => "arena",
                        "local.cube" => "cube",
                        "local.paper" => "table",
                        _ => "blade",
                    }
            );
            let check = if id == "local.paper"
                || id == "local.cube" && d["calibration"]["stage"] == "expedition"
            {
                paper::verify(
                    &d["calibration"],
                    &current_policy,
                    &d["context"],
                    id == "local.paper",
                )
            } else if id == "local.cube" {
                cube::verify(&d["calibration"], &current_policy, &d["context"])
            } else if id == "local.arena" {
                ensure!(d["calibration"]["teamVersion"] == 2, "缺少独立队友保护证据");
                arena::verify_team(&d["calibration"], &current_policy, &d["context"])
            } else if id == "local.fruit" {
                academy::waves(&d["calibration"], &current_policy, actor, &d["context"])
            } else if d["calibration"]["stage"] == "reactor" {
                academy::course(&d["calibration"], &current_policy, actor, &d["context"])
            } else {
                racing::verify(&d["calibration"], &current_policy)
            };
            if let Err(ref rejection) = check
                && let Some(h) = &prior
            {
                let tx = self
                    .db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if let Some(rev) = feedback {
                    ensure!(
                        rev == player::revision(&tx, id, actor)?,
                        "反馈已变化，丢弃研究结果"
                    );
                }
                if current(&tx, id)? == prior
                    && tx.query_row("SELECT generation FROM routing", [], |r| r.get::<_, i64>(0))?
                        == generation
                {
                    if let Some(job) = job {
                        let score: Score =
                            serde_json::from_value(d["calibration"]["score"].clone())?;
                        ensure!(
                            job.hash == *h
                                && (1..=4096).contains(&score.tried)
                                && score.held_before.unsigned_abs() <= 10_000_000
                                && score.held_after.unsigned_abs() <= 10_000_000
                        );
                        job.settle(
                            &tx,
                            actor,
                            Some((
                                score.tried as i64,
                                score.held_after.saturating_sub(score.held_before),
                                false,
                            )),
                        )?;
                        tx.execute("INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'离线自学未提交',?,?)",params![id,h,rejection.to_string(),actor])?;
                    }
                    if automatic
                        && tx.query_row(
                            "SELECT EXISTS(SELECT 1 FROM autolearn WHERE provider=? AND actor=?)",
                            [id, actor],
                            |q| q.get::<_, bool>(0),
                        )?
                    {
                        tx.execute(
                            "INSERT OR IGNORE INTO failed_probe VALUES(?,?,?)",
                            params![h, actor, d["context"].to_string()],
                        )?;
                        if job.is_some() {
                            adaptive::continue_search(&tx, h, id, actor, &d["context"])?;
                        }
                    }
                    growth::result(&tx, h, actor, d, false)?;
                } else {
                    bail!("研究期间游戏已变更")
                }
                tx.commit()?;
            }
            if job.is_some() {
                check.context(training::Observation)?
            } else {
                check?
            }
        } else if let Some(d) = &mut development
            && d["world"] == 1
            && prior.is_none()
            && let Some((score, proof, from)) =
                practice::bootstrap(&self.db, actor, id, &kit.data, &current_policy)?
        {
            d["from"] = json!(from);
            d["transfer"] = proof;
            score
        } else if let Some(d) = &mut development
            && prior.is_none()
            && let Some(donor) = kit.donor.as_deref()
            && let Ok(other) = load(root, donor)
            && other.source.is_none()
        {
            let public = if let Some(hash) = current(&self.db, &other.id)? {
                let p = self.package(&hash)?;
                let r: Ranker = serde_json::from_value(p.manifest["ranker"].clone())?;
                ensure!(r.features == other.data.features);
                d["from"] = json!(format!("{} 公共策略", other.name));
                r.base
            } else {
                d["from"] = json!(format!("{} 公共训练集", other.name));
                other
                    .data
                    .fit(&Program {
                        weights: vec![0; other.data.features.len()],
                    })?
                    .program
            };
            let (score, detail) =
                kit.data
                    .transfer(&current_policy, &other.data.features, &public)?;
            d["transfer"] = detail;
            score
        } else {
            kit.data.fit(&current_policy)?
        };
        ensure!(
            score.passed,
            "训练或保留集无严格改善，保留原版。{}",
            json!(score)
        );
        let r = Ranker {
            program: score.program.clone(),
            base: initial.unwrap_or_else(|| score.program.clone()),
            features: kit.data.features,
            adapter,
        };
        let dir = self.base.join(format!("draft-{key}"));
        fs::create_dir(&dir)?;
        let src = crate::adapters::kit_dir(root, id)?.join("game-runtime.exe");
        regular(&src, false)?;
        ensure!(fs::metadata(&src)?.len() < 240 << 20);
        fs::copy(src, dir.join("game-runtime.exe"))?;
        fs::write(
            dir.join("plugin.json"),
            serde_json::to_vec(&manifest(id, &version_name, &r))?,
        )?;
        let p = Package::inspect(&dir)?;
        let catalog = Catalog::parse(p.probe()?)?;
        ensure!(
            catalog.games.len() == 1
                && catalog.games[0].id == kit.game
                && catalog.games[0].name == kit.name
        );
        let mut rpc = p.start(Arc::default(), true)?;
        for batch in kit
            .data
            .train
            .iter()
            .chain(&kit.data.hold)
            .collect::<Vec<_>>()
            .chunks(16)
        {
            check(
                &mut rpc,
                &r,
                batch.iter().map(|c| c.actions.clone()).collect(),
            )?;
        }
        let replay = rpc.call(
            json!({"op":"rehearse","world":matches!(id,"local.maze"|"local.strike"|"local.ink"|"local.race"|"local.fruit"|"local.arena"|"local.cube"|"local.paper")}),
        )?;
        // Scores can exceed the puzzle step budget during a single combo.
        let score_game = matches!(
            id,
            "local.ink"
                | "local.strike"
                | "local.race"
                | "local.fruit"
                | "local.arena"
                | "local.cube"
                | "local.paper"
        );
        let limit = if score_game { u32::MAX as u64 } else { 10_000 };
        ensure!(
            replay["completed"] == true
                && replay["moves"]
                    .as_u64()
                    .is_some_and(|x| x > 0 && x <= limit)
                && (!score_game
                    || replay["validation"]["total"]
                        .as_u64()
                        .is_some_and(|n| n > 0))
                && (id != "local.ink"
                    || replay["validation"]["flips"]
                        .as_u64()
                        .is_some_and(|n| n > 0)),
            "候选未达到原游戏验收条件 {replay}"
        );
        drop(rpc);
        if let Some(d) = &mut development {
            if let Some(rev) = feedback {
                d["feedbackRevision"] = json!(rev);
            }
            d["moves"] = replay["moves"].clone();
            if d["world"] == 1 {
                d["validation"] = replay["validation"].clone();
                d["frames"] = replay["frames"].clone();
            }
            if d["family"] == "orbit" {
                ensure!(replay["hits"] == 0 && replay["moves"].as_u64().unwrap_or(0) >= 3);
                d["frames"] = replay["frames"].clone();
                d["validation"] = replay["validation"].clone();
            }
        }
        if id == "local.race" && r.program.weights[0] > 4 {
            ensure!(
                replay["validation"]["reactor"] == true
                    && replay["validation"]["brakes"].as_u64().unwrap_or_default() > 0
                    && replay["validation"]["hits"] == 0
                    && replay["validation"]["total"] == 100
            );
        }
        let t = Ticket {
            development,
            key: key.into(),
            id: id.into(),
            actor: actor.into(),
            prior,
            generation,
            revision,
            digest: p.hash,
            version: version_name,
            score,
            name: kit.name,
        };
        self.queue_ticket(t, automatic, job)
    }
    fn queue_ticket(
        &mut self,
        t: Ticket,
        automatic: bool,
        job: Option<&training::Job>,
    ) -> Result<Ticket> {
        let (key, id, actor) = (&t.key, &t.id, &t.actor);
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        valid(&tx, &t)?;
        if let Some(job) = job {
            ensure!(t.prior.as_ref() == Some(&job.hash) && t.id == job.id);
            job.settle(
                &tx,
                actor,
                Some((
                    t.score.tried as i64,
                    t.score.held_after.saturating_sub(t.score.held_before),
                    true,
                )),
            )?;
        }
        if automatic {
            ensure!(tx.query_row("SELECT EXISTS(SELECT 1 FROM autolearn WHERE provider=?1 AND actor=?2) AND NOT EXISTS(SELECT 1 FROM pending WHERE id=?1 AND actor=?2)",[id,actor],|r|r.get::<_,bool>(0))?,"自动生成已取消");
        }
        let old = tx
            .query_row(
                "SELECT key FROM pending WHERE id=? AND actor=?",
                [id, actor],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        tx.execute(
            "INSERT OR REPLACE INTO pending VALUES(?,?,?,?)",
            params![key, id, actor, serde_json::to_string(&t)?],
        )?;
        tx.execute(
            "INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'候选待审',?,?)",
            params![id, t.digest, t.summary(), actor],
        )?;
        if automatic && let Some(hash) = &t.prior {
            training::notify(&tx, hash, actor, 1)?;
        }
        tx.commit()?;
        if let Some(k) = old {
            let _ = clean(&self.base, &k);
        }
        Ok(t)
    }
    pub fn approve_ticket(&mut self, t: &Ticket, actor: &str) -> Result<Route> {
        ensure!(
            t.matches_actor(actor)
                && t.score.passed
                && self.pending(&t.id, actor)?.as_ref() == Some(t),
            "当前角色或候选已变更"
        );
        valid(&self.db, t)?;
        let p = Package::inspect(&self.base.join(format!("draft-{}", t.key)))?;
        ensure!(
            p.id == t.id
                && p.version == t.version
                && p.hash == t.digest
                && p.manifest["ranker"]["program"] == json!(t.score.program),
            "待审包已变更"
        );
        ensure!(!runtime_upgrade::needs_upgrade(&p)?, "候选运行时已过期");
        if t.runtime_only() {
            let old = self.package(t.prior.as_deref().context("旧版本")?)?;
            ensure!(
                old.manifest["ranker"] == p.manifest["ranker"]
                    && !runtime_upgrade::needs_upgrade(&p)?,
                "运行时升级改变了策略"
            );
        }
        let r = self.publish(p, &t.digest, Some(t))?;
        let _ = clean(&self.base, &t.key);
        Ok(r)
    }
}
