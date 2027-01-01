//! In-game advice uses allowlisted structured signals, never game-provided prose.
use crate::sense::{Objective, Role, Scene};
use std::time::{Duration, Instant};

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Impact {
    pub helped: u32,
    pub neutral: u32,
    pub hurt: u32,
    bases: i32,
    lives: i32,
    kills: i32,
}
impl Impact {
    pub fn count(&self) -> u64 {
        u64::from(self.helped) + u64::from(self.hurt) + u64::from(self.neutral)
    }
    pub fn valid(&self, tick: u32) -> bool {
        let n = self.count();
        n <= u64::from(tick)
            && u64::from(self.bases.unsigned_abs()) <= n
            && u64::from(self.lives.unsigned_abs()) <= n * 8
            && u64::from(self.kills.unsigned_abs()) <= n * 24
    }
    pub fn recap(&self, won: bool) -> String {
        let title = if won {
            "守住了！"
        } else {
            "这次没守住。"
        };
        let note = if self.lives < 0 {
            "对照里你的生命损失更少，我得多留意你身边的敌人。"
        } else if self.bases < 0 {
            "对照里基地更安全，我得早点回防。"
        } else if self.helped == 0 && self.hurt == 0 {
            "短时对照没看出差别，还不能判断我帮上忙了没有。"
        } else {
            return format!(
                "**{title}** 短时模拟估计，我有 {} 段帮上了忙，{} 段反而不利。",
                self.helped, self.hurt
            );
        };
        format!("**{title}** {note}")
    }
    pub fn summary(&self) -> String {
        if self.count() == 0 {
            return "还在观察配合效果。".into();
        }
        format!(
            "**配合复盘**\n\n用相同的主人操作，对照我原地不动的短时模拟。估计有帮助 {} 段，持平 {} 段，负贡献 {} 段。分段累计差值为主人生命 {:+}、基地存活 {:+}、团队击破 {:+}。这些是模拟差值，不代表实际救下的次数。",
            self.helped, self.neutral, self.hurt, self.lives, self.bases, self.kills
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Cue {
    Order(Order),
    Tank(Role),
    Tight,
    High,
}
impl Cue {
    fn read(scene: &Scene) -> Option<Self> {
        match scene.objective.as_ref()? {
            Objective::Support { role, .. } => Some(Self::Tank(*role)),
            Objective::Merge { empty, pairs, .. } if *empty < 3 && *pairs > 0 => Some(Self::Tight),
            Objective::Blocks { height, rows, .. }
                if u16::from(*height) * 4 >= u16::from(*rows) * 3 =>
            {
                Some(Self::High)
            }
            _ => None,
        }
    }
    fn priority(self) -> u8 {
        match self {
            Self::Tank(Role::Base) => 3,
            Self::Tank(Role::Rescue) | Self::Tight | Self::High => 2,
            _ => 1,
        }
    }
    fn text(self) -> &'static str {
        match self {
            Self::Order(Order::Follow) => "**我跟上了。** 主人留意正面，我照看侧翼。",
            Self::Order(Order::Attack) => "**我先推进。** 可以一起上了。",
            Self::Order(Order::Sync) => "**一起落笔。** 我会配合墨线的节奏。",
            Self::Order(Order::Fast) => "**我加快白笔。** 需要停一下就说「白笔等我」。",
            Self::Order(_) => "**收到。** 我按你的指令配合。",
            Self::Tank(Role::Base) => "**后方有敌人！** 我回防，主人留意基地两侧。",
            Self::Tank(Role::Rescue) => "**敌人靠近你了！** 我来支援，先找掩体。",
            Self::Tank(Role::Lead) => "**我来开路。** 主人帮我看住侧面吧。",
            Self::Tank(Role::Cover) => "**我来掩护。** 主人可以找机会往前推进。",
            Self::Tight => "**空格快用完了。** 先合并相邻方块腾位置吧。",
            Self::High => "**快堆到顶了！** 先清行，别再留空洞了。",
        }
    }
}
#[derive(Default)]
pub struct Calls {
    last: Option<(Instant, Cue)>,
    showing: Option<(Instant, Cue)>,
    candidate: Option<Cue>,
    tick: u32,
}
impl Calls {
    pub fn observe(
        &mut self,
        at: Instant,
        tick: u32,
        scene: Option<&Scene>,
        cooperation: Option<&Cooperation>,
    ) {
        if tick < self.tick {
            *self = Self::default()
        }
        self.tick = tick;
        let cue = scene.and_then(|s| {
            if let Some(c) = cooperation
                && (s.game == "fps-v1"
                    || s.game == "ink-v1"
                    || c.order == Order::Follow && c.action == Order::Follow)
            {
                return (c.action != Order::Auto).then_some(Cue::Order(c.action));
            }
            Cue::read(s)
        });
        self.update(at, cue);
    }
    fn update(&mut self, now: Instant, next: Option<Cue>) {
        let stable = self.candidate == next;
        self.candidate = next;
        if self.showing.is_some_and(|(_, c)| Some(c) != next) {
            self.showing = None;
        }
        let Some(cue) = next else { return };
        if !stable && cue.priority() == 1 {
            return;
        }
        if let Some((when, old)) = self.last {
            let delay = if old == cue {
                35
            } else if cue.priority() > old.priority() {
                3
            } else {
                10
            };
            if now.duration_since(when) < Duration::from_secs(delay) {
                return;
            }
        }
        self.last = Some((now, cue));
        self.showing = self.last;
    }
    pub fn note(&self, now: Instant) -> Option<String> {
        self.showing
            .filter(|(when, _)| now.duration_since(*when) < Duration::from_millis(2700))
            .map(|(_, c)| c.text().into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suppress_flapping_expire_and_escalate() {
        let t = Instant::now();
        let mut q = Calls::default();
        let cover = Some(Cue::Tank(Role::Cover));
        q.update(t, cover);
        assert!(q.note(t).is_none());
        q.update(t, cover);
        assert!(q.note(t).unwrap().contains("掩护"));
        let later = t + Duration::from_secs(4);
        q.update(later, cover);
        assert!(q.note(later).is_none());
        q.update(later, Some(Cue::Tank(Role::Base)));
        assert!(q.note(later).unwrap().contains("回防"));
        q.update(later, None);
        assert!(q.note(later).is_none());
    }
    #[test]
    fn invalid_counts_cannot_overflow() {
        let mut a = Impact {
            helped: 1,
            neutral: 3,
            hurt: 0,
            bases: 1,
            lives: 1,
            kills: 1,
        };
        assert!(a.valid(400));
        assert!(a.recap(false).contains("没守住"));
        a.lives = -1;
        assert!(a.recap(true).contains("生命损失"));
        a.lives = 1;
        assert!(!a.valid(2));
        a.lives = i32::MIN;
        assert!(!a.valid(400));
        a.neutral = u32::MAX;
        assert!(!a.valid(u32::MAX));
    }
}
pub use crate::orders::Order;
impl Order {
    pub fn allowed(self, id: &str) -> bool {
        use Order::*;
        match id {
            "tank-v1" => matches!(self, Auto | Cover | Follow | Attack | Base),
            "fps-v1" => matches!(self, Auto | Cover | Follow | Attack),
            "ink-v1" => matches!(self, Auto | Wait | Sync | Fast),
            _ => false,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "自动配合",
            Self::Cover => "掩护",
            Self::Follow => "跟随支援",
            Self::Attack => "前出进攻",
            Self::Base => "回防基地",
            Self::Wait => "白笔等待",
            Self::Sync => "同步落笔",
            Self::Fast => "加快落笔",
        }
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cooperation {
    pub order: Order,
    pub action: Order,
    pub revision: u32,
    pub windows: u32,
    goal: i32,
    owner: i32,
    asset: i32,
}
impl Cooperation {
    pub fn valid(&self, game: &str) -> bool {
        self.order.allowed(game)
            && self.action.allowed(game)
            && self.windows <= 1_000_000
            && [self.goal, self.owner, self.asset]
                .iter()
                .all(|v| v.unsigned_abs() <= 1024 * self.windows)
    }
    pub fn summary(&self, game: &str) -> String {
        let status = format!(
            "指令为「{}」，当前{}。",
            self.order.name(),
            self.action.name()
        );
        if self.windows == 0 {
            return format!("{status}还在观察长期效果。");
        }
        let (a, b, c) = match game {
            "ink-v1" => ("双笔净进度", "回退及重规划扣分", "进度差扣分"),
            "fps-v1" => ("比分优势差", "主人少阵亡", "队友少阵亡"),
            _ => ("目标分差", "主人生命差", "基地存活差"),
        };
        let scope = match game {
            "ink-v1" => "落笔观察",
            "fps-v1" => "另一阵型对照",
            _ => "延迟对照",
        };
        format!(
            "{status}累计 {} 段{scope}。{a} {:+}，{b} {:+}，{c} {:+}。",
            self.windows, self.goal, self.owner, self.asset
        )
    }
}
#[cfg(test)]
mod orders {
    use super::*;
    #[test]
    fn only_known_orders_and_per_game_metrics() {
        assert_eq!(Order::parse("帮我守家！"), Some(Order::Base));
        assert!(!Order::Base.allowed("fps-v1"));
        assert!(!Order::Attack.allowed("ink-v1"));
        assert_eq!(Order::parse("跟着我');alert(1)"), None);
        let mut state = Cooperation {
            order: Order::Wait,
            action: Order::Wait,
            revision: 3,
            windows: 1,
            goal: 3,
            owner: 0,
            asset: -1,
        };
        assert!(state.valid("ink-v1"));
        assert!(!state.valid("tank-v1"));
        state.asset = i32::MIN;
        assert!(!state.valid("ink-v1"));
    }
}
