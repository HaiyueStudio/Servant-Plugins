pub const ID: &str = "whale-maker";
pub const NAME: &str = "鲸屿制造";
pub const N: usize = 3;
pub const FLAG_TICKS: i32 = 47;
pub const SPEED: f64 = 5.5;
pub const ACCEL: f64 = 30.0;
pub const JUMP: f64 = 13.5;
pub const RISE: f64 = 20.0;
pub const CUT: f64 = 65.0;
pub const FALL: f64 = 30.0;
pub const HZ: f64 = 120.0;
pub const LEAD: f64 = 0.65;
pub const GOAL: f64 = 49.0;
pub const FLAG_LEAD: f64 = 2.14;
pub const GAPS: [(f64, f64); N] = [(11.0, 3.0), (24.0, 4.0), (37.0, 5.0)];
pub fn jump_program(ticks: i32) -> i32 {
    if ticks > 0 { ticks } else { 20 }
}
