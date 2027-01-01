//! Rank possible controls using this scope's play, not offline simulator scores.
//! Ranking only nominates a challenger. The same four-game gate decides adoption.
use super::*;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Fit {
    pub hash: String,
    pub version: String,
    pub games: i64,
    pub clean: i64,
    pub mean: i64,
    pub votes: i64,
    pub estimate: i64,
}
pub(super) fn ranked(db: &Connection, actor: &str, id: &str, safety: i64) -> Result<Vec<Fit>> {
    let mut q = db.prepare(
        "SELECT b.hash,b.version,count(*),sum(r.clean),sum(r.score),
            sum(CASE rating WHEN 1 THEN 1 WHEN 2 THEN -1 ELSE 0 END)
        FROM player_round r JOIN builds b ON r.source=b.hash AND r.provider=b.provider
        WHERE r.actor=? AND r.provider=? AND NOT b.bad GROUP BY b.hash ORDER BY max(r.n) DESC",
    )?;
    let mut rows = q
        .query_map([actor, id], |r| {
            Ok(Fit {
                hash: r.get(0)?,
                version: r.get(1)?,
                games: r.get(2)?,
                clean: r.get(3)?,
                mean: r.get::<_, i64>(4)? / r.get::<_, i64>(2)?,
                votes: r.get(5)?,
                estimate: 0,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    score(&mut rows, safety);
    Ok(rows)
}
fn score(rows: &mut [Fit], safety: i64) {
    let high = rows
        .iter()
        .filter(|r| r.games >= 2)
        .map(|r| r.mean)
        .max()
        .unwrap_or(0);
    for row in rows.iter_mut() {
        let result = if high > 0 {
            (100 * row.mean / high).min(100)
        } else {
            50
        };
        // Two neutral observations temper the score for little-used versions.
        let combined =
            (100 - safety) * result * row.games / 100 + safety * row.clean + 20 * row.votes;
        row.estimate = ((100 + combined) / (row.games + 2)).clamp(0, 100);
    }
    rows.sort_by_key(|r| std::cmp::Reverse((r.games >= 2, r.estimate, r.games)));
}
impl Store {
    pub fn nominate(&mut self, actor: &str) -> Result<String> {
        let r = self.selected()?.context("请选择游戏")?;
        ensure!(library::supported(&r.id), "当前游戏暂不支持策略对照");
        let active = self.package(&r.hash)?;
        let program = candidates::settings(&self.db, &r.hash, actor)?;
        let profile = research::profile(&self.db, actor)?;
        let list = ranked(&self.db, actor, &r.id, profile.safety)?;
        let best = list
            .iter()
            .find(|x| {
                x.games >= 2
                    && x.hash != r.hash
                    && candidates::settings(&self.db, &x.hash, actor).is_ok_and(|p| p != program)
                    && self
                        .package(&x.hash)
                        .is_ok_and(|p| library::compatible(&active, &p))
            })
            .context("需要另一个至少实玩两局、程序不同且运行时兼容的个人策略")?;
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        valid_route(&tx, &r)?;
        research::available(&tx, &r.id, actor)?;
        let now = research::profile(&tx, actor)?;
        ensure!(
            now.safety == profile.safety && ranked(&tx, actor, &r.id, now.safety)? == list,
            "画像或战绩已变化，请重新选择"
        );
        ensure!(
            library::source(&tx, &r.hash, actor)? == r.hash,
            "请先解除固定"
        );
        ensure!(
            !research::running(&tx, &r.hash, actor)?,
            "已有正在进行的对照"
        );
        ensure!(
            tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM builds WHERE hash=? AND provider=? AND NOT bad)",
                [&best.hash, &r.id],
                |q| q.get::<_, bool>(0)
            )?,
            "策略已隔离"
        );
        tx.execute(
            "INSERT OR IGNORE INTO comparison_pref VALUES(?,?)",
            [&r.id, actor],
        )?;
        research::arm(&tx, &r.hash, &best.hash, actor)?;
        player::changed(&tx, &r, actor)?;
        tx.commit()?;
        Ok(format!(
            "已选 {} 作为对照，{} 局，适配分 {}。\n{}",
            best.version,
            best.games,
            best.estimate,
            self.research_status(actor)?
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preference_reverses_challenger_but_one_off_cannot_win() {
        let mut fits = [
            Fit {
                version: "fast".into(),
                games: 8,
                clean: 3,
                mean: 100,
                ..Default::default()
            },
            Fit {
                version: "safe".into(),
                games: 8,
                clean: 8,
                mean: 65,
                ..Default::default()
            },
            Fit {
                version: "chance".into(),
                games: 1,
                clean: 1,
                mean: 9999,
                ..Default::default()
            },
        ];
        score(&mut fits, 70);
        assert_eq!(fits[0].version, "safe");
        score(&mut fits, 25);
        assert_eq!(fits[0].version, "fast");
        fits[0].votes = -8;
        fits[1].votes = 8;
        score(&mut fits, 25);
        assert_eq!(fits[0].version, "safe");
    }
}
