//! A temporary opening adjustment. Reconstruct it from the private, bounded
//! record each time. Never rewrite the long-term rate or a trained policy.
use super::{PACE_MIN_ROUNDS, PACE_MIN_TREND};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) const LIMIT: i64 = 12;
const STABLE: usize = 3;
const MIN_SAMPLES: i64 = 12;
const MAX_SPREAD: i64 = 12;
const MIN_GAP: i64 = 25;
const MAX_ADJUSTMENT: i64 = 20;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Round {
    pub number: i64,
    pub won: i64,
    pub samples: i64,
    pub measured: i64,
    pub applied: Option<i64>,
}
impl Round {
    fn valid(&self) -> bool {
        (0..=1).contains(&self.won)
            && (3..=100000).contains(&self.samples)
            && (0..=100).contains(&self.measured)
            && self.applied.is_none_or(|v| (0..=100).contains(&v))
    }
}

#[derive(Debug)]
pub(crate) struct Shift {
    pub before: i64,
    pub now: i64,
    pub count: usize,
    pub required: usize,
}
impl Shift {
    pub fn confirmed(&self) -> bool {
        self.count >= self.required
    }
    fn adjust(&self, baseline: i64) -> i64 {
        if !self.confirmed() {
            return baseline;
        }
        // Respect the direction of the change even if the moving average
        // already crossed the new median, e.g. after a policy rollback.
        let gap = self.now - baseline;
        if gap.signum() != (self.now - self.before).signum() {
            return baseline;
        }
        baseline + gap.signum() * ((gap.abs() * 2 + 1) / 3).min(MAX_ADJUSTMENT)
    }
}

fn stable(rows: &[Round]) -> Option<(i64, i64, i64)> {
    let mut rates = rows.iter().map(|v| v.measured).collect::<Vec<_>>();
    rates.sort_unstable();
    let low = *rates.first()?;
    let high = *rates.last()?;
    if high - low > MAX_SPREAD
        || (rows.len() >= STABLE
            && rows[..STABLE].iter().map(|v| v.samples).sum::<i64>() < MIN_SAMPLES)
    {
        return None;
    }
    Some((low, high, rates[rates.len() / 2]))
}

// Newest first. We require a complete winning suffix, a distinct stable
// reference group immediately before it, and no holes across either group.
// One or two changes can be described but never accelerate the recommendation.
fn detect(rounds: i64, rows: &[Round]) -> Option<Shift> {
    let wins = rows
        .iter()
        .enumerate()
        .take_while(|(index, row)| {
            row.number == rounds - *index as i64 && row.won == 1 && row.valid()
        })
        .count();
    for count in 1..=wins.saturating_sub(STABLE) {
        let Some((new_low, new_high, _)) = stable(&rows[..count]) else {
            continue;
        };
        let Some((old_low, old_high, before)) = stable(&rows[count..count + STABLE]) else {
            continue;
        };
        if new_low - old_high >= MIN_GAP || old_low - new_high >= MIN_GAP {
            let (_, _, now) = stable(&rows[..count.min(STABLE)])?;
            // A quick return to a familiar level can be regular alternation.
            // Wait for two more consistent wins before accelerating again.
            let repeated = (0..=1).any(|extra| {
                let start = count + STABLE + extra;
                start + 2 <= wins
                    && rows[start..start + 2]
                        .iter()
                        .all(|v| (v.measured - now).abs() <= MAX_SPREAD)
            });
            // Without enough prior wins, absence of a return pattern is
            // not evidence that a new habit will last.
            let required = if repeated || wins - count < STABLE + 2 {
                STABLE + 2
            } else {
                STABLE
            };
            return Some(Shift {
                before,
                now,
                count,
                required,
            });
        }
    }
    None
}

pub(crate) struct History {
    pub rounds: i64,
    pub baseline: i64,
    pub trend: i64,
    pub rows: Vec<Round>,
    pub shift: Option<Shift>,
    pub invalid: bool,
    pub fast: bool,
}

impl History {
    // The caller owns the transaction for the authorization, version and data.
    pub fn read(db: &Connection, scope: &str, game: &str, version: &str) -> Result<Option<Self>> {
        let Some((rounds, baseline, trend))=db.query_row(
            "SELECT rounds,pace,success FROM driver_pace WHERE scope=? AND driver=? AND version=?",
            params![scope,game,version],
            |r| Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?)),
        ).optional()? else {return Ok(None)};
        let mut stmt = db.prepare(
            "SELECT round_no,won,samples,measured,applied FROM pace_recent
            WHERE scope=? AND driver=? AND version=? AND round_no>? AND round_no<=?
            ORDER BY round_no DESC LIMIT ?",
        )?;
        let mut result = stmt.query(params![
            scope,
            game,
            version,
            rounds.saturating_sub(LIMIT),
            rounds,
            LIMIT
        ])?;
        let mut rows = Vec::new();
        let mut invalid = !(1..=999999999999_i64).contains(&rounds)
            || !(0..=100).contains(&baseline)
            || !(0..=100).contains(&trend);
        while let Some(r) = result.next()? {
            let row = Round {
                number: r.get(0)?,
                won: r.get(1)?,
                samples: r.get(2)?,
                measured: r.get(3)?,
                applied: r.get(4)?,
            };
            if !row.valid() || row.number < 1 {
                invalid = true;
                break;
            }
            rows.push(row);
        }
        let shift = if invalid { None } else { detect(rounds, &rows) };
        let fast = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pace_follow WHERE scope=?)",
            [scope],
            |row| row.get(0),
        )?;
        Ok(Some(Self {
            fast,
            rounds,
            baseline,
            trend,
            rows,
            shift,
            invalid,
        }))
    }

    pub fn next(&self, enabled: bool) -> Option<i64> {
        if !enabled || self.invalid || self.rounds < PACE_MIN_ROUNDS || self.trend < PACE_MIN_TREND
        {
            return None;
        }
        if !self.fast {
            return Some(self.baseline);
        }
        Some(
            self.shift
                .as_ref()
                .map_or(self.baseline, |s| s.adjust(self.baseline)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sequence(values: &[i64]) -> Vec<Round> {
        values
            .iter()
            .enumerate()
            .rev()
            .map(|(i, &measured)| Round {
                number: i as i64 + 1,
                won: 1,
                samples: 4,
                measured,
                applied: None,
            })
            .collect()
    }

    #[test]
    fn requires_separation_continuity_and_evidence_on_both_sides() {
        let rows = sequence(&[20, 22, 24, 51, 49, 61]);
        let s = detect(6, &rows).unwrap();
        assert_eq!((s.before, s.now, s.count), (22, 51, 3));
        assert_eq!((s.required, s.adjust(31)), (5, 31));
        let s = detect(8, &sequence(&[21, 20, 20, 22, 24, 51, 49, 61])).unwrap();
        assert!(s.confirmed());
        assert_eq!(s.adjust(31), 44);
        assert_eq!(s.adjust(53), 53);
        assert_eq!(s.adjust(0), 20);
        assert!(detect(7, &rows).is_none());
        for i in 0..rows.len() {
            let mut test = rows.clone();
            test[i].won = 0;
            assert!(detect(6, &test).is_none());
            test[i] = rows[i];
            test[i].samples = 3;
            assert!(detect(6, &test).is_none());
            test[i] = rows[i];
            test[i].number += 1;
            assert!(detect(6, &test).is_none());
        }
        for case in [
            [20, 22, 24, 48, 50, 51], // below the separation threshold
            [20, 22, 33, 90, 90, 90], // reference too noisy
            [20, 22, 32, 70, 70, 83], // recent group too noisy
            [10, 90, 10, 90, 10, 90], // alternation
        ] {
            assert!(detect(6, &sequence(&case)).is_none());
        }
        for n in [1, 2] {
            let shift = detect(3 + n, &rows[3 - n as usize..]).unwrap();
            assert!(!shift.confirmed());
            assert_eq!(shift.adjust(31), 31);
        }
        let backwards = detect(8, &sequence(&[98, 99, 99, 95, 100, 0, 4, 1])).unwrap();
        assert_eq!(backwards.adjust(57), 37);
        assert_eq!(backwards.adjust(0), 0);
    }

    #[test]
    fn next_round_forecast_is_bounded_in_causal_replays() {
        // Estimates are taken BEFORE revealing this round. Record errors in
        // pace points, not scores or claims about treatment effects.
        for mode in [
            "steady",
            "reversal",
            "spikes",
            "alternating",
            "short",
            "short4",
            "medium",
        ] {
            let (mut old, mut new, mut changed, mut improved, mut worse, mut unguarded) =
                (0i64, 0i64, 0, 0, 0, 0i64);
            for seed in 1..=128_u32 {
                let mut state = seed;
                let mut baseline = 50;
                let mut rows = Vec::new();
                for i in 0..64_i64 {
                    let mut change = detect(i, &rows);
                    let forecast = change.as_ref().map_or(baseline, |s| s.adjust(baseline));
                    let simple = change.as_mut().map_or(baseline, |s| {
                        s.required = STABLE;
                        s.adjust(baseline)
                    });
                    assert!(
                        (0..=100).contains(&forecast)
                            && (forecast - baseline).abs() <= MAX_ADJUSTMENT
                    );
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    let noise = ((state >> 16) % 11) as i64 - 5;
                    let high = match mode {
                        "steady" => false,
                        "reversal" => i / 12 % 2 == 1,
                        "spikes" => i % 9 == 5,
                        "alternating" => i % 2 == 0,
                        "short" => i / 3 % 2 == 1,
                        "short4" => i / 4 % 2 == 1,
                        "medium" => i / 6 % 2 == 1,
                        _ => unreachable!(),
                    } ^ (seed % 2 == 1);
                    let measured = if high { 85 } else { 15 } + noise;
                    if i >= 2 {
                        let previous = (baseline - measured).abs();
                        let updated = (forecast - measured).abs();
                        old += previous;
                        unguarded += (simple - measured).abs();
                        new += updated;
                        changed += i32::from(baseline != forecast);
                        improved += i32::from(updated < previous);
                        worse += i32::from(updated > previous);
                    }
                    baseline = if i == 0 {
                        measured
                    } else {
                        (baseline * 3 + measured + 2) / 4
                    };
                    rows.insert(
                        0,
                        Round {
                            number: i + 1,
                            won: 1,
                            samples: 11,
                            measured,
                            applied: None,
                        },
                    );
                    rows.truncate(LIMIT as usize);
                }
            }
            eprintln!(
                "PACE {mode} total=7936 baseline={old} uncautious={unguarded} adapted={new} adjusted={changed} improved={improved} worse={worse}"
            );
            match mode {
                "reversal" => assert!(changed > 0 && new < old),
                "short" => assert!(new < unguarded && changed == 0),
                // Four-round cycles can benefit from the aggressive version.
                // The conservative rule aims only for baseline parity here.
                "short4" => assert_eq!((new, changed), (old, 0)),
                "medium" => assert!(new < old),
                _ => assert_eq!(changed, 0),
            }
        }
    }
}
