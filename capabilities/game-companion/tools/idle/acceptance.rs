// Injected only into an independent test build, never into the candidate.
use crate::{hya::Pose, redraw::needed, roles::Pack};

#[test]
fn idle_motion_matches_hya() -> anyhow::Result<()> {
    for name in ["whale", "maple"] {
        let pack = Pack::load(name)?;
        for n in [128, 256, 320, 384, 512, 768] {
            let mut presented: Option<(Pose, i32)> = None;
            let mut changed = 0;
            let mut reused = 0;
            for i in 0..7200 {
                let now = i as f32 / 120.;
                let mut sample = pack.idle.sample(now);
                sample.placement[1] *= pack.character.personality.motion;
                let marker = |p: Pose| (p.placement[1] * n as f32).round();
                if needed(presented, sample, n, true) {
                    changed += 1;
                    presented = Some((sample, n));
                } else {
                    reused += 1;
                }
                let (actual, size) = presented.unwrap();
                assert_eq!(size, n);
                assert_eq!(actual.uv, sample.uv);
                assert_eq!(marker(actual), marker(sample));
                assert_eq!(actual.placement[0], sample.placement[0]);
                assert_eq!(actual.placement[2..], sample.placement[2..]);
                assert!((actual.placement[1] - sample.placement[1]).abs() * n as f32 <= 0.125);
                assert!(pack.atlas.hit(actual, 0.5, 0.5));
                assert!(!pack.atlas.hit(actual, 0.01, 0.01));
            }
            assert!(changed > 100 && reused > 0);
        }
    }
    Ok(())
}

#[test]
fn active_motion_has_no_dead_band() -> anyhow::Result<()> {
    for name in ["whale", "maple"] {
        let pack = Pack::load(name)?;
        let mut last = None;
        for i in 0..400 {
            let pose = pack.wave.sample(i as f32 / 120.);
            assert_eq!(needed(last, pose, 256, false), last != Some((pose, 256)));
            last = Some((pose, 256));
        }
    }
    Ok(())
}

#[test]
fn wake_scale_uv_and_accumulation() -> anyhow::Result<()> {
    let p = Pack::load("whale")?.idle.sample(0.);
    let same = Some((p, 256));
    assert!(needed(None, p, 256, true));
    assert!(needed(same, p, 384, true));
    assert!(!needed(same, p, 256, true));
    let mut small = p;
    small.placement[1] += 0.0625 / 256.;
    assert!(!needed(same, small, 256, true));
    assert!(needed(same, small, 256, false));
    small.placement[1] += 0.07 / 256.;
    assert!(needed(same, small, 256, true));
    for index in [0, 2, 3] {
        let mut changed = p;
        changed.placement[index] += 0.00001;
        assert!(needed(same, changed, 256, true));
    }
    let mut blink = p;
    blink.uv[0] = 1. / 3.;
    assert!(needed(same, blink, 256, true));
    let mut rest = p;
    rest.placement[1] = 0.;
    let mut almost = rest;
    almost.placement[1] = 0.0001;
    assert!(needed(Some((almost, 256)), rest, 256, true));
    Ok(())
}
