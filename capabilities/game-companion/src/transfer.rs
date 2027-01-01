//! Transfer a validated program, never a board or a game save. Feature slots
//! are translated by role and sign. Tactics transfer structure, not inputs.
use crate::arcade::*;
use anyhow::Result;
#[derive(Clone, Debug)]
pub struct Donor {
    pub game: Game,
    pub original: String,
    pub adapted: String,
}
fn relatives(g: Game) -> &'static [Game] {
    match g {
        MINE => &[GLOBE],
        GLOBE => &[MINE],
        GEMS => &[MERGE, BLOCKS, SUDOKU],
        MERGE => &[GEMS, BLOCKS, CRATE],
        BLOCKS => &[GEMS, MERGE, SUDOKU],
        SUDOKU => &[CRATE, BLOCKS, GEMS],
        CRATE => &[SUDOKU, MERGE, BLOCKS],
        POOL => &[POOL3, PONG],
        POOL3 => &[POOL, PONG],
        PONG => &[POOL, POOL3],
        TANK => &[FPS],
        FPS => &[TANK],
        MCR => &[SPIDER, INK],
        SPIDER => &[MCR, INK, PATH],
        PATH => &[INK, SPIDER],
        INK => &[PATH, SPIDER, MCR],
        _ => &[],
    }
}
// Greedy reward, space, combinations, roughness, extremes, alignment,
// ordering and progress. Negative indices denote a cost.
fn slots(g: Game) -> [i8; 8] {
    match g {
        MERGE => [1, 2, 3, 4, 5, 6, 7, 8],
        GEMS => [1, 3, 6, 4, 7, 8, 5, 2],
        BLOCKS => [3, -2, -4, -5, -6, -7, -8, 1],
        SUDOKU => [2, 8, 5, 3, -4, 6, 7, 1],
        CRATE => [5, 1, 3, 6, 4, 8, 7, 2],
        _ => unreachable!(),
    }
}
fn adapt(from: Game, to: Game, code: &str) -> Option<String> {
    if !from.accepts(code) || !relatives(to).contains(&from) {
        return None;
    }
    if to.mine() || !to.plans() {
        return Some(code.into());
    }
    let (expr, schedule) = code.split_once('Z').unwrap_or((code, ""));
    let mode = if expr.as_bytes()[2] == b'G' {
        'G'
    } else if !to.evolves() {
        'L'
    } else {
        expr.as_bytes()[2] as char
    };
    let mut out = format!("P{}{mode}", if to.evolves() { 2 } else { 1 });
    let dest = slots(to);
    for op in expr.bytes().skip(3) {
        if op.is_ascii_lowercase() {
            let src = slots(from)[(op - b'a') as usize];
            let i = dest.iter().position(|s| s.abs() == src.abs())?;
            let key = (b'a' + i as u8) as char;
            if dest[i] == src {
                out.push(key)
            } else {
                out.push_str(&format!("0{key}S"))
            }
        } else if !to.evolves() && matches!(op, b'Q' | b'R' | b'T') {
            // Preserve the topology where possible on the smaller P1 VM.
            if op != b'Q' {
                out.push(if op == b'R' { 'S' } else { 'X' })
            }
        } else {
            out.push(op as char)
        }
    }
    if !schedule.is_empty() {
        out.push('Z');
        out.push_str(schedule)
    }
    to.accepts(&out).then_some(out)
}
pub fn select(store: &Store, job: &Job) -> Result<Option<Donor>> {
    for &game in relatives(job.game) {
        let original = store.code(game)?;
        if let Some(adapted) = adapt(game, job.game, &original)
            && adapted != job.previous
            && !matches!(
                (job.game, adapted.as_str()),
                (SUDOKU, "P2La") | (GEMS, "P2Ga") | (BLOCKS, "P2Ga4Mc3MSbSdS")
            )
        {
            return Ok(Some(Donor {
                game,
                original,
                adapted,
            }));
        }
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_targets_have_a_source() {
        for &g in CATALOG {
            let from = relatives(g)[0];
            let c = if from.mine() {
                "W1DHS3333"
            } else if from.evolves() {
                "P2BabAQZ351"
            } else if from.plans() {
                "P1LabAZ351"
            } else {
                "0120123K45671"
            };
            let mapped = adapt(from, g, c).unwrap();
            assert!(g.accepts(&mapped));
            assert!(adapt(g, g, &mapped).is_none());
        }
        assert_eq!(adapt(BLOCKS, GEMS, "P2La2MbS").unwrap(), "P2Lb2M0hSS");
        assert!(adapt(GLOBE, GEMS, "W1D0000").is_none());
    }
}
