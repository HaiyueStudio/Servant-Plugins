//! A dedicated desktop Work pairing is separate from the MCP transport.
//! Only the interactive project center has this private stdio entry point.
use super::*;
use serde::{Deserialize, Serialize};
mod rpc;
#[cfg(test)]
mod tests;
mod turns;
trait Backend {
    fn call(&mut self, method: &str, params: Value) -> Result<Value>;
}

pub(super) fn setup(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS work_links(
        owner INTEGER PRIMARY KEY REFERENCES grants ON DELETE CASCADE,
        destination BLOB NOT NULL, session TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS work_claims(
            message INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
            owner INTEGER NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
            client TEXT NOT NULL UNIQUE);
        CREATE TABLE IF NOT EXISTS work_submissions(
            message INTEGER PRIMARY KEY REFERENCES receipts(id) ON DELETE CASCADE,
            owner INTEGER NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
            client TEXT NOT NULL UNIQUE);",
    )?;
    Ok(())
}
pub(super) fn is_work(db: &Connection, id: i64) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM work_links WHERE owner=?)",
        [id],
        |r| r.get(0),
    )?)
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("缺少工作会话参数")
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
fn directory(s: &str) -> Result<String> {
    let path = s.trim_end_matches(['\\', '/']).replace('/', "\\");
    workspace::fingerprint(&root_uri(&path))?;
    Ok(path)
}
fn root_uri(path: &str) -> String {
    format!(
        "file:///{}",
        path.replace('\\', "/")
            .replace('%', "%25")
            .replace('#', "%23")
    )
}
fn account(api: &mut impl Backend) -> Result<String> {
    let reply = api.call("account/read", json!({"refreshToken":false}))?;
    let a = &reply["account"];
    ensure!(
        a["type"] == "chatgpt" && a["email"].as_str().is_some_and(|s| !s.is_empty()),
        "请先用 ChatGPT 账号登录本机 Codex 工作区"
    );
    Ok(hash(
        &json!(["work-account", a["email"], a["workspaceName"]]).to_string(),
    ))
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Target {
    thread: String,
    cwd: String,
    account: String,
    project: Option<String>,
}

impl Target {
    fn matches(&self, row: &Value) -> bool {
        row["id"] == self.thread
            && row["ephemeral"] == false
            && row["archived"] != true
            && row["cwd"].as_str().and_then(|s| directory(s).ok()).as_ref() == Some(&self.cwd)
            && row
                .get("projectId")
                .is_some_and(|p| *p == json!(self.project))
    }
    fn verify(&self, api: &mut impl Backend) -> Result<()> {
        ensure!(
            account(api)? == self.account,
            "登录账号或工作区已改变，请重新配对"
        );
        let res = api.call(
            "thread/list",
            json!({"includedThreadIds":[self.thread],"cwd":self.cwd,
            "currentAccountOnly":true,"projectId":self.project,"archived":false,"useStateDbOnly":true,"limit":1}),
        )?;
        let rows = res["data"].as_array().context("客户端未返回会话")?;
        ensure!(
            rows.len() == 1 && self.matches(&rows[0]),
            "会话不属于当前账号、目录或项目，或已归档"
        );
        Ok(())
    }
    fn label(&self) -> Value {
        json!({"thread":self.thread,"cwd":self.cwd,"project":self.project,"accountTag":&self.account[..8]})
    }
}
fn pending(db: &Connection, v: &Value) -> Result<()> {
    ensure!(db.query_row("SELECT EXISTS(SELECT 1 FROM pairing WHERE code=? AND scope=? AND project=? AND expires>unixepoch())",
        params![field(v,"code")?,field(v,"scope")?,field(v,"name")?],|r|r.get::<_,bool>(0))?,"请先从当前桌宠申请配对，或刷新核对码");
    Ok(())
}
fn list(db: &Connection, api: &mut impl Backend, v: &Value) -> Result<(Vec<Target>, Value)> {
    pending(db, v)?;
    let cwd = directory(field(v, "cwd")?)?;
    let mut params = json!({"cwd":cwd,"currentAccountOnly":true,"archived":false,"useStateDbOnly":true,"limit":50,"sortKey":"updated_at"});
    if let Some(s) = v["thread"].as_str().filter(|s| !s.trim().is_empty()) {
        let id = s
            .trim()
            .strip_prefix("codex://threads/")
            .unwrap_or(s.trim());
        ensure!(uuid(id), "请填写工作会话 UUID 或 codex://threads/ 链接");
        params["includedThreadIds"] = json!([id]);
    }
    let fingerprint = account(api)?;
    let reply = api.call("thread/list", params.clone())?;
    let mut choices = vec![];
    let mut labels = vec![];
    for row in reply["data"]
        .as_array()
        .context("会话索引不可用")?
        .iter()
        .take(50)
    {
        let id = field(row, "id")?;
        let target = Target {
            thread: id.into(),
            cwd: cwd.clone(),
            account: fingerprint.clone(),
            project: row["projectId"].as_str().map(str::to_owned),
        };
        if !uuid(id)
            || !target.matches(row)
            || (!params["includedThreadIds"].is_null() && params["includedThreadIds"][0] != id)
        {
            continue;
        }
        let mut label = target.label();
        label["updated"] = row["updatedAt"].clone();
        labels.push(label);
        choices.push(target);
    }
    pending(db, v)?;
    Ok((choices, json!({"threads":labels})))
}
struct Link {
    id: i64,
    scope: String,
    name: String,
    revision: i64,
    session: String,
    target: Target,
    mode: String,
    expires: i64,
    cursor: Option<String>,
    review: Option<(i64, String, String, Instant)>,
}
impl Link {
    fn enter(
        db: &Connection,
        api: &mut impl Backend,
        v: &Value,
        new: Option<Target>,
    ) -> Result<Self> {
        ensure!(v["confirm"] == true, "需要本机确认");
        let scope = field(v, "scope")?.to_owned();
        let name = field(v, "name")?.to_owned();
        let session = vault::random::<16>()?;
        let pair = new.is_some();
        let target = if let Some(t) = new {
            pending(db, v)?;
            ensure!(field(v, "cwd")? == t.cwd, "选定目录已改变");
            t
        } else {
            let g = local(db, &scope, &name)?;
            ensure!(v["id"] == g.id, "授权已更换");
            pause::check_snapshot(db, v)?;
            let sealed: Vec<u8> = db
                .query_row(
                    "SELECT destination FROM work_links WHERE owner=?",
                    [g.id],
                    |r| r.get(0),
                )
                .context("请使用独立的工作会话授权")?;
            serde_json::from_str(&vault::recover(
                &format!("servant.destination.v1/{}", g.id),
                &sealed,
            )?)?
        };
        target.verify(api)?;
        let active_only = v["current"] == true;
        ensure!(!active_only || v["latest"] != true, "请选择一种收件范围");
        let baseline = turns::latest(api, &target, v["latest"] == true, active_only)?;
        let tx = mail::transaction(db)?;
        if pair {
            let mut request = v.clone();
            request["root"] = json!(root_uri(&target.cwd));
            let created = approval::create(&tx, &request)?;
            let id = created["id"].as_i64().context("无法创建授权")?;
            // Distinct DPAPI label: a downgraded MCP process cannot recover this key.
            let (selector, data): (String, Vec<u8>) = tx.query_row(
                "SELECT selector,sealed FROM profiles WHERE owner=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let key = vault::recover(&format!("servant.profile.v1/{selector}"), &data)?;
            let replacement = vault::protect(&format!("servant.work.v1/{selector}"), &key)?;
            tx.execute(
                "UPDATE profiles SET sealed=? WHERE owner=?",
                params![replacement, id],
            )?;
            let dest = vault::protect(
                &format!("servant.destination.v1/{id}"),
                &serde_json::to_string(&target)?,
            )?;
            tx.execute(
                "INSERT INTO work_links(owner,destination,session) VALUES(?,?,?)",
                params![id, dest, session],
            )?;
        }
        let g = local(&tx, &scope, &name)?;
        if !pair {
            ensure!(v["id"] == g.id, "授权已变更");
            pause::check_snapshot(&tx, v)?;
            ensure!(
                tx.execute(
                    "UPDATE work_links SET session=? WHERE owner=?",
                    params![session, g.id]
                )? == 1
            );
        }
        let expires = tx.query_row("SELECT expires FROM grants WHERE id=?", [g.id], |r| {
            r.get(0)
        })?;
        let link = Self {
            id: g.id,
            scope,
            name,
            revision: pause::revision(&tx, g.id)?,
            session,
            target,
            mode: g.mode,
            expires,
            cursor: baseline,
            review: None,
        };
        if v["latest"] == true || active_only {
            link.check(&tx)?.check(true)?;
        } else {
            link.check(&tx)?;
        }
        tx.execute(
            "UPDATE profiles SET contacted=unixepoch() WHERE owner=?",
            [link.id],
        )?;
        tx.commit()?;
        Ok(link)
    }
    fn check(&self, db: &Connection) -> Result<Grant> {
        let g = local(db, &self.scope, &self.name)?;
        ensure!(self.id==g.id&&self.mode==g.mode&&pause::revision(db,g.id)?==self.revision&&
          db.query_row("SELECT EXISTS(SELECT 1 FROM work_links w JOIN grants g ON w.owner=g.id WHERE owner=? AND session=? AND expires=?)",
          params![self.id,self.session,self.expires],|r|r.get::<_,bool>(0))? &&
          workspace::binding(db,g.id)?==Some(workspace::fingerprint(&root_uri(&self.target.cwd))?),
          "工作会话已断开、过期或在另一窗口接管，请重新连接");
        Ok(g)
    }
    fn info(&self) -> Value {
        let mut v = self.target.label();
        v["id"] = json!(self.id);
        v["revision"] = json!(self.revision);
        v["mode"] = json!(self.mode);
        v["expires"] = json!(self.expires);
        v
    }
}

#[derive(Default)]
struct Session {
    choices: Vec<Target>,
    request: Option<Value>,
    active: Option<Link>,
}
impl Session {
    fn handle(&mut self, db: &Connection, api: &mut impl Backend, v: &Value) -> Result<Value> {
        let op = field(v, "op")?;
        if let Some(link) = &mut self.active {
            return match op {
                "poll" => link.poll(db, api),
                "preview" => link.preview(db, v["inspect"] == true),
                "resolve" | "end_wait" => link.resolve(db, api, v),
                "send" => link.submit(db, api, v),
                _ => bail!("已绑定工作会话，请关闭窗口后重选"),
            };
        }
        let request = json!([v["code"], v["scope"], v["name"]]);
        let target = match op {
            "list" => {
                self.choices.clear();
                let (choices, out) = list(db, api, v)?;
                self.request = Some(request);
                self.choices = choices;
                return Ok(out);
            }
            "pair" => {
                ensure!(
                    self.request.as_ref() == Some(&request),
                    "核对码或授权对象已变化，请重新查询"
                );
                let id = field(v, "thread")?;
                Some(
                    self.choices
                        .iter()
                        .find(|c| c.thread == id)
                        .context("请先核对该目录的会话")?
                        .clone(),
                )
            }
            "open" => None,
            _ => bail!("请先完成本机工作会话配对"),
        };
        let link = Link::enter(db, api, v, target)?;
        let out = link.info();
        self.active = Some(link);
        Ok(out)
    }
}

pub(crate) fn serve() -> Result<()> {
    let db = open()?;
    let mut api = rpc::Client::start()?;
    let mut session = Session::default();
    let mut stdin = std::io::stdin().lock();
    loop {
        let mut line = vec![];
        if stdin.by_ref().take(32769).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        ensure!(line.len() <= 32768 && line.last() == Some(&b'\n'));
        let result = serde_json::from_slice(&line)
            .map_err(anyhow::Error::from)
            .and_then(|v| session.handle(&db, &mut api, &v));
        let answer = match result {
            Ok(data) => json!({"ok":true,"data":data}),
            Err(e) => json!({"ok":false,"message":e.to_string()}),
        };
        writeln!(std::io::stdout(), "{answer}")?;
        std::io::stdout().flush()?;
    }
    Ok(())
}
