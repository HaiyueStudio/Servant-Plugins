// Synthesized from 2237 distinct behaviors. L1 error 0.
#[allow(unused_variables, unused_parens)]
pub fn priority(distance: i32, risk: i32) -> i32 {
    let distance = distance.clamp(0, 32);
    let risk = risk.clamp(0, 4);
    (((((distance + risk) * 2) + risk) + risk) + risk)
}
