use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Think,
    Ponder,
    Play,
    Sleep,
    Eat,
    Pat,
    Controller,
    Win,
    Praise,
    Typing,
    Run,
    Lift,
    Carry,
    Toss,
    Clap,
    Ready,
    Sad,
    Tap,
    Blast,
}
pub const SEMANTICS: [(Action, &str); 19] = [
    (Action::Think, "think"),
    (Action::Ponder, "ponder"),
    (Action::Play, "play"),
    (Action::Sleep, "sleep"),
    (Action::Eat, "eat"),
    (Action::Pat, "pat"),
    (Action::Controller, "controller"),
    (Action::Win, "celebrate"),
    (Action::Praise, "praise"),
    (Action::Typing, "typing"),
    (Action::Run, "run"),
    (Action::Lift, "lift"),
    (Action::Carry, "carry"),
    (Action::Toss, "toss"),
    (Action::Clap, "clap"),
    (Action::Ready, "ready"),
    (Action::Sad, "sad"),
    (Action::Tap, "tap"),
    (Action::Blast, "blast"),
];
fn random() -> u32 {
    let mut bytes = [0; 4];
    if unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            4,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } == 0
    {
        u32::from_le_bytes(bytes)
    } else {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    }
}
/// Short local lines. Rotate per outcome so a winning streak doesn't repeat the same line.
#[derive(Default)]
pub struct Lines {
    next: [Option<usize>; 2],
}
impl Lines {
    pub fn choose(&mut self, result: crate::wire::Winner, role: &str) -> (Action, &'static str) {
        let (action, lines) = match result {
            crate::wire::Winner::Pet => (
                Action::Win,
                [
                    "耶，我赢咯！",
                    "拿下啦！再来一局吗？",
                    "嘿嘿，这局我赢啦！",
                    if role == "maple" {
                        "赢啦！尾巴都翘起来啦！"
                    } else {
                        "赢啦！开心得想冒泡泡！"
                    },
                ],
            ),
            crate::wire::Winner::Player => (
                Action::Praise,
                [
                    "主人好厉害！给你点赞！",
                    "哇，主人这局打得真漂亮！",
                    "主人赢啦！我得向你学两招！",
                    "这局我服啦，主人真棒！",
                ],
            ),
        };
        let slot = &mut self.next[usize::from(action == Action::Praise)];
        let i = slot.unwrap_or_else(|| random() as usize % lines.len());
        *slot = Some((i + 1) % lines.len());
        (action, lines[i])
    }
}
