#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Auto,
    Cover,
    Follow,
    Attack,
    Base,
    Wait,
    Sync,
    Fast,
}
impl Order {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().trim_end_matches(['！', '!', '。']) {
            "自动配合" | "恢复自动" | "自由发挥" => Self::Auto,
            "帮我守家" | "守家" | "回防基地" => Self::Base,
            "跟着我" | "跟紧我" => Self::Follow,
            "掩护我" | "帮我掩护" => Self::Cover,
            "一起进攻" | "帮我开路" => Self::Attack,
            "白笔等我" | "等我一下" => Self::Wait,
            "同步落笔" | "跟着我画" => Self::Sync,
            "白笔快点" | "加快落笔" => Self::Fast,
            _ => return None,
        })
    }
}
