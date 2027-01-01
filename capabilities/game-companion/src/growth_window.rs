//! Native, read-only view. The calling character and its snapshots are frozen
//! for this window; reopening reads the latest committed version.
use super::*;
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};
const WIDTH: i32 = 800;
const HEIGHT: i32 = 570;
const NAVY: u32 = 0x152841;
const MUTE: u32 = 0x516982;
const PAPER: u32 = 0xf1f5f9;
const MINT: u32 = 0x00796e;
const WHITE: u32 = 0xffffff;
struct Dashboard {
    actor: String,
    pages: Vec<Page>,
    selected: usize,
    stars: bool,
    research: bool,
    round: usize,
    fits: bool,
}
fn rgb(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
fn star_pos(i: usize, n: usize) -> (i32, i32) {
    let t = std::f64::consts::TAU * i as f64 / n.max(1) as f64 - std::f64::consts::FRAC_PI_2;
    (249 + (168. * t.cos()) as i32, 286 + (168. * t.sin()) as i32)
}
fn tab_step(n: usize) -> i32 {
    (752 / n.max(1) as i32).min(152)
}
struct Canvas(HDC);
impl Canvas {
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let rect = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            let brush = CreateSolidBrush(rgb(color));
            FillRect(self.0, &rect, brush);
            DeleteObject(brush);
        }
    }
    fn label(&self, x: i32, y: i32, size: i32, color: u32, label: &str) {
        let label = label.encode_utf16().collect::<Vec<_>>();
        unsafe {
            let f = CreateFontW(
                -size,
                0,
                0,
                0,
                if size >= 18 { 650 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                w!("Microsoft YaHei UI"),
            );
            let old = SelectObject(self.0, f);
            SetTextColor(self.0, rgb(color));
            SetBkMode(self.0, TRANSPARENT as i32);
            TextOutW(self.0, x, y, label.as_ptr(), label.len() as i32);
            SelectObject(self.0, old);
            DeleteObject(f);
        }
    }
    fn line(&self, a: (i32, i32), b: (i32, i32), color: u32) {
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, rgb(color));
            let old = SelectObject(self.0, pen);
            MoveToEx(self.0, a.0, a.1, null_mut());
            LineTo(self.0, b.0, b.1);
            SelectObject(self.0, old);
            DeleteObject(pen);
        }
    }
    fn disc(&self, x: i32, y: i32, r: i32, c: u32) {
        unsafe {
            let b = CreateSolidBrush(rgb(c));
            let old = SelectObject(self.0, b);
            let old_pen = SelectObject(self.0, GetStockObject(NULL_PEN));
            Ellipse(self.0, x - r, y - r, x + r + 1, y + r + 1);
            SelectObject(self.0, old_pen);
            SelectObject(self.0, old);
            DeleteObject(b);
        }
    }
    fn stars(&self, d: &Dashboard) {
        let sky = 0x091727;
        let ice = 0x95b4ce;
        let mint = 0x65efcf;
        let gold = 0xffcf78;
        self.fill(0, 0, WIDTH, HEIGHT, sky);
        for i in 1..220 {
            self.fill(
                12 + (i * 431) % 474,
                80 + (i * i * 197 + i * 311) % 430,
                if i % 7 == 0 { 2 } else { 1 },
                1,
                if i % 3 == 0 { 0x6588ac } else { 0x355067 },
            );
        }
        self.fill(24, 24, 4, 30, mint);
        self.label(42, 20, 25, WHITE, "技能星图");
        self.label(
            169,
            29,
            14,
            ice,
            &format!("{} 款游戏   /   点击星点查看", d.pages.len()),
        );
        self.label(509, 29, 14, ice, "Tab  成长中心    ←  →  切换    Esc  退出");
        let Some(p) = d.pages.get(d.selected) else {
            self.label(45, 194, 21, WHITE, "等待第一颗星");
            self.label(
                46,
                236,
                16,
                ice,
                "安装支持复盘的陪玩插件，完成对局后再来查看已掌握的技能。",
            );
            return;
        };
        let n = d.pages.len();
        let actor = match d.actor.as_str() {
            "whale" => "小鲸",
            "maple" => "小枫",
            "rin" => "凛",
            _ => "伙伴",
        };
        for radius in [168, 100, 48] {
            for i in 0..160 {
                let a = i as f64 * std::f64::consts::TAU / 160.;
                let point = |t: f64| {
                    (
                        249 + (radius as f64 * t.cos()) as i32,
                        286 + (radius as f64 * t.sin()) as i32,
                    )
                };
                self.line(point(a), point(a + 0.027), 0x203f55);
            }
        }
        let pos = |i| star_pos(i, n);
        for (i, g) in d.pages.iter().enumerate() {
            self.line(
                (249, 286),
                pos(i),
                if i == d.selected { 0x389a92 } else { 0x30546a },
            );
            if let Some((id, used)) = &g.link
                && let Some(j) = d.pages.iter().position(|x| x.id == *id)
            {
                let (a, b) = (pos(i), pos(j));
                self.line(a, b, if *used { mint } else { gold });
                self.disc(
                    (a.0 + b.0) / 2,
                    (a.1 + b.1) / 2,
                    4,
                    if *used { mint } else { gold },
                );
            }
        }
        self.disc(249, 286, 44, 0x12354c);
        self.disc(249, 286, 36, 0x19475b);
        self.label(if actor == "凛" { 239 } else { 229 }, 271, 20, WHITE, actor);
        for (i, g) in d.pages.iter().enumerate() {
            let (x, y) = pos(i);
            let focus = d.selected == i;
            let glow = if focus { mint } else { 0x89aee9 };
            self.disc(
                x,
                y,
                if focus { 26 } else { 21 },
                if focus { 0x155452 } else { 0x142e4a },
            );
            self.disc(x, y, 14, glow);
            self.disc(x, y, 12, sky);
            self.disc(x, y, 6, glow);
            self.line((x - 9, y), (x + 10, y), WHITE);
            self.line((x, y - 9), (x, y + 10), WHITE);
            let name = g.name.chars().take(8).collect::<String>();
            let width = name
                .chars()
                .map(|c| if c.is_ascii() { 8 } else { 15 })
                .sum::<i32>();
            self.fill(x - width / 2 - 5, y + 28, width + 10, 24, sky);
            self.label(
                x - width / 2,
                y + 29,
                15,
                if focus { mint } else { WHITE },
                &name,
            );
            for (k, (_, _, lit)) in g.skills.iter().enumerate() {
                self.disc(
                    x + (k as i32 - 1) * 13,
                    y - 33,
                    4,
                    if *lit { mint } else { 0x425c70 },
                );
            }
        }
        self.fill(495, 73, 281, 435, 0x11283f);
        self.label(516, 91, 22, WHITE, &p.name);
        self.label(
            516,
            130,
            14,
            ice,
            &format!("v{}     {}型     {} 局", p.version, p.style, p.plays),
        );
        self.fill(516, 164, 238, 1, 0x2b455c);
        for (j, (name, caption, lit)) in p.skills.iter().enumerate() {
            let y = 184 + 44 * j as i32;
            self.disc(523, y + 10, 5, if *lit { mint } else { 0x54748d });
            self.label(540, y, 16, if *lit { WHITE } else { ice }, name);
            self.label(633, y + 2, 13, ice, caption);
        }
        self.fill(516, 318, 238, 1, 0x2b455c);
        self.label(516, 336, 14, mint, &p.research);
        let link = p.link.as_ref().and_then(|(k, used)| {
            d.pages.iter().find(|g| g.id == *k).map(|g| {
                format!(
                    "{}  ·  {}",
                    g.name,
                    if *used {
                        "迁移已采用"
                    } else {
                        "迁移未采用"
                    }
                )
            })
        });
        self.label(
            516,
            369,
            14,
            gold,
            link.as_deref().unwrap_or("本地独立训练"),
        );
        for (i, t) in p
            .lesson
            .chars()
            .collect::<Vec<_>>()
            .chunks(16)
            .take(3)
            .enumerate()
        {
            self.label(
                516,
                408 + i as i32 * 23,
                14,
                0xc4d7eb,
                &t.iter().collect::<String>(),
            );
        }
        self.disc(30, 539, 4, mint);
        self.label(44, 529, 14, ice, "已掌握");
        self.disc(127, 539, 4, 0x54748d);
        self.label(141, 529, 14, ice, "待验证");
        self.line((227, 539), (253, 539), mint);
        self.label(263, 529, 14, ice, "采用迁移");
        self.line((354, 539), (380, 539), gold);
        self.label(391, 529, 14, ice, "未采用");
        self.label(514, 529, 14, ice, "当前角色快照   ·   重新打开刷新");
    }
    fn fit_panel(&self, p: &Page) {
        let profile = &p.profile;
        self.fill(24, 146, 752, 246, WHITE);
        self.label(44, 162, 20, NAVY, "策略适配度");
        self.label(
            176,
            168,
            14,
            MUTE,
            "本游戏近 48 局   /   显示前 5 个来源   /   两局起可提名",
        );
        self.fill(43, 201, 707, 1, 0xe2eaf1);
        for (x, s) in [
            (44, "策略来源"),
            (188, "局数"),
            (257, "安全局"),
            (337, "平均成绩"),
            (448, "净好评"),
            (540, "适配分"),
        ] {
            self.label(x, 210, 14, MUTE, s);
        }
        for (i, v) in p.fits.iter().take(5).enumerate() {
            let y = 237 + 29 * i as i32;
            let ink = if v.games >= 2 { MINT } else { MUTE };
            self.label(
                44,
                y,
                16,
                NAVY,
                &format!(
                    "{} {}",
                    v.version,
                    if v.hash == p.active { "· 当前" } else { "" }
                ),
            );
            self.label(189, y, 16, NAVY, &v.games.to_string());
            self.label(259, y, 16, NAVY, &v.clean.to_string());
            self.label(339, y, 16, NAVY, &v.mean.to_string());
            self.label(450, y, 16, NAVY, &format!("{:+}", v.votes));
            self.fill(541, y + 6, 150, 9, 0xe8eff6);
            self.fill(541, y + 6, (v.estimate * 150 / 100) as i32, 9, ink);
            self.label(704, y, 16, ink, &v.estimate.to_string());
        }
        if p.fits.is_empty() {
            self.label(44, 270, 17, MUTE, "此档案还没有可用于排名的实战记录。");
        }
        self.fill(24, 407, 752, 133, NAVY);
        self.label(44, 422, 18, WHITE, "长期画像");
        self.label(160, 425, 15, 0x8ce5db, &profile.label());
        self.label(44, 462, 15, WHITE, &p.axes.label(&p.id));
        self.label(
            44,
            493,
            15,
            0xc7d8ea,
            if p.axes.muted {
                "主动询问已关闭   ·   右键可恢复   ·   动作频率含自动操作"
            } else {
                "主动询问已开启   ·   右键可调整陪玩偏好   ·   动作频率按千个自动帧统计，含自动操作"
            },
        );
        self.label(
            25,
            547,
            13,
            MUTE,
            "按 P 返回实战对照    ·    适配分用于初选，不是胜率",
        );
    }
    fn research(&self, d: &Dashboard, p: &Page) {
        if d.fits {
            self.fit_panel(p);
            return;
        }
        const BLUE: u32 = 0x4866b0;
        const PALE: u32 = 0xe4edf5;
        const SEA: u32 = 0x64e9d0;
        let t = &p.trial;
        let profile = &p.profile;
        self.fill(24, 146, 454, 240, WHITE);
        self.fill(493, 146, 283, 240, NAVY);
        self.fill(24, 401, 454, 140, WHITE);
        self.fill(493, 401, 283, 140, WHITE);
        self.label(
            42,
            161,
            19,
            NAVY,
            if p.long.is_some() {
                "本轮实战"
            } else {
                "实战对照"
            },
        );
        let title = if t.id > 0 {
            format!("当前 {}   /   对照 {}", p.version, t.version)
        } else {
            format!("当前版本 {}", p.version)
        };
        self.label(164, 165, 14, MUTE, &title);
        let max = t.rows.iter().map(|s| s.score).max().unwrap_or(0).max(1);
        if t.id == 0 {
            self.label(
                43,
                218,
                19,
                NAVY,
                if !library::supported(&p.id) {
                    "此游戏尚未接入策略对照"
                } else if p.comparing {
                    "等待新的个人策略通过审批"
                } else {
                    "尚未开启自动对照"
                },
            );
            self.label(
                43,
                259,
                15,
                MUTE,
                "同一档案、相同运行时，两套已批准的个人策略。",
            );
            self.label(43, 288, 15, MUTE, "每轮 4 局，长期对照共 3 轮。");
            self.label(43, 337, 14, MINT, "右键服务管理 → 个人策略自动对照");
        } else {
            for i in 0..4 {
                let x = 49 + i as i32 * 107;
                let current = matches!(i, 0 | 3);
                let ink = if current { MINT } else { BLUE };
                let is_selected = i == d.round;
                if is_selected {
                    self.fill(x - 8, 195, 95, 141, 0xf3f7fa);
                }
                self.fill(x, 313, 79, 2, PALE);
                if let Some(row) = t.rows.get(i) {
                    let h = (84 * row.score / max) as i32;
                    if h > 0 {
                        self.fill(x + 13, 313 - h, 53, h, ink);
                    }
                    self.label(x + 11, 287 - h, 17, NAVY, &row.score.to_string());
                    self.disc(
                        x + 70,
                        298 - h,
                        4,
                        if row.clean { 0x27b58e } else { 0xda8038 },
                    );
                } else {
                    self.label(
                        x + 17,
                        267,
                        14,
                        MUTE,
                        if t.state == 0 {
                            "待采集"
                        } else {
                            "无记录"
                        },
                    );
                }
                self.label(
                    x + 10,
                    318,
                    14,
                    ink,
                    &format!("{}  {}", i + 1, if current { "当前" } else { "对照" }),
                );
            }
            if let Some(s) = t.rows.get(d.round) {
                self.label(
                    44,
                    353,
                    14,
                    NAVY,
                    &format!(
                        "第 {} 局    {} {}   ·   自动 {} 帧   ·   {}",
                        d.round + 1,
                        p.unit,
                        s.score,
                        s.frames,
                        if s.clean { "安全" } else { "有失误" }
                    ),
                );
            } else {
                self.label(44, 353, 14, MUTE, "点击柱形或按 1–4 查看对局细节");
            }
        }
        self.label(
            512,
            163,
            14,
            0xbcd4e9,
            &format!(
                "{}    ·    {}/4 局",
                if p.comparing {
                    "自动对照开启"
                } else {
                    "自动对照关闭"
                },
                t.rows.len()
            ),
        );
        self.label(
            512,
            191,
            21,
            SEA,
            if p.pinned && t.state != 2 {
                "手动固定历史策略"
            } else {
                t.label()
            },
        );
        self.label(512, 234, 14, 0xbcd4e9, "每组净优势    当前减去对照");
        for (pair, x) in [(0, 513), (1, 641)] {
            let v = t.delta(pair);
            self.label(
                x,
                257,
                27,
                if v.is_some_and(|x| x < 0) {
                    0xffbf80
                } else {
                    WHITE
                },
                &v.map_or_else(|| "—".into(), |v| format!("{v:+}")),
            );
        }
        self.fill(513, 301, 239, 1, 0x385371);
        let safety = if t.id > 0 { t.safety } else { profile.safety };
        self.label(
            512,
            313,
            14,
            WHITE,
            &format!("安全 {safety}%    /    表现 {}%", 100 - safety),
        );
        self.label(
            512,
            343,
            14,
            0xbcd4e9,
            if p.long.is_some() {
                "满 6 对评估 · 降级须安全不减"
            } else {
                "两组均 ≤ −10 且安全不减才降级"
            },
        );
        self.label(43, 415, 18, NAVY, "离线研究");
        if let Some((tries, gain, ok)) = p.results.last() {
            self.label(
                152,
                418,
                14,
                MUTE,
                &format!(
                    "最近搜索 {tries} 次   ·   {}",
                    if *ok { "提交候选" } else { "未提交" }
                ),
            );
            let scale = p
                .results
                .iter()
                .map(|(_, g, _)| g.abs())
                .max()
                .unwrap_or(1)
                .max(1);
            self.fill(44, 488, 231, 1, PALE);
            for (i, (_, g, _)) in p.results.iter().enumerate() {
                let h = (30 * g.abs() / scale).max(2) as i32;
                self.fill(
                    45 + 29 * i as i32,
                    if *g >= 0 { 488 - h } else { 489 },
                    18,
                    h,
                    if *g >= 0 { MINT } else { 0xdb8750 },
                );
            }
            self.label(296, 455, 14, MUTE, "最近保留集收益");
            self.label(296, 478, 23, NAVY, &format!("{gain:+}"));
        } else {
            self.label(
                43,
                467,
                15,
                MUTE,
                "暂无自动研究记录，开启自学并完成有效对局后更新。",
            );
        }
        self.label(512, 415, 18, NAVY, "跨游戏画像");
        self.label(657, 418, 14, MINT, "查看适配分  ›");
        self.label(
            512,
            447,
            14,
            MUTE,
            &format!(
                "{} 款有效  ·  {} 局  ·  {} 条评价",
                profile.games, profile.rounds, profile.ratings
            ),
        );
        self.fill(513, 479, 239, 8, BLUE);
        self.fill(513, 479, (239 * profile.safety / 100) as i32, 8, MINT);
        self.label(512, 499, 14, MINT, &format!("安全 {}%", profile.safety));
        self.label(
            665,
            499,
            14,
            BLUE,
            &format!("表现 {}%", 100 - profile.safety),
        );
        self.label(
            25,
            547,
            13,
            MUTE,
            &p.long
                .as_ref()
                .map(|s| format!("{}    ·    仅供参考，重复场景可能相关", s.label()))
                .unwrap_or_else(|| {
                    "重新打开刷新    ·    对照权重在开始时锁定    ·    每次重新启动游戏采集一局"
                        .into()
                }),
        );
    }
    fn draw(&self, d: &Dashboard) {
        if d.stars {
            self.stars(d);
            return;
        }
        self.fill(0, 0, WIDTH, HEIGHT, PAPER);
        self.fill(0, 0, WIDTH, 78, NAVY);
        self.fill(26, 24, 5, 30, 0x4de5c8);
        self.label(
            44,
            20,
            25,
            WHITE,
            if d.research {
                "陪玩研究中心"
            } else {
                "陪玩成长中心"
            },
        );
        let actor = match d.actor.as_str() {
            "whale" => "小鲸",
            "maple" => "小枫",
            "rin" => "凛",
            s => s,
        };
        self.label(
            225,
            29,
            15,
            0xa4f2dc,
            &format!(
                "{}   /   {}型",
                actor.chars().take(14).collect::<String>(),
                d.pages
                    .get(d.selected)
                    .map_or_else(|| academy::personality(&d.actor), |p| p.style)
            ),
        );
        self.label(
            509,
            29,
            14,
            0xc3d1df,
            if d.research {
                "P  画像    R  成长    ← →  切换    Esc  关闭"
            } else {
                "R  研究    Tab  星图    ← →  切换    Esc  关闭"
            },
        );
        let Some(p) = d.pages.get(d.selected) else {
            self.label(46, 146, 22, NAVY, "还没有支持复盘的游戏");
            self.label(
                46,
                192,
                16,
                MUTE,
                "从「自主开发陪玩插件」安装极速新星、水果忍者、墨游、空袭或重力迷宫，完成对局后再来查看。",
            );
            return;
        };
        for (i, tab) in d.pages.iter().enumerate() {
            let x = 24 + (i as i32) * tab_step(d.pages.len());
            let active = d.selected == i;
            self.fill(
                x,
                94,
                tab_step(d.pages.len()) - 4,
                37,
                if active { MINT } else { 0xdfe8f1 },
            );
            self.label(
                x + 7,
                101,
                if d.pages.len() > 5 { 14 } else { 16 },
                if active { WHITE } else { NAVY },
                &tab.name,
            );
        }
        if d.research {
            self.research(d, p);
            return;
        }
        self.fill(24, 146, 752, 210, WHITE);
        self.label(
            44,
            161,
            18,
            NAVY,
            &format!("近 {} 局 · {}", p.outcomes.len(), p.unit),
        );
        self.label(44, 195, 13, MUTE, "从左至右按时间排列");
        self.label(44, 229, 32, MINT, &p.best.to_string());
        self.label(44, 274, 14, MUTE, "历史最高");
        self.label(
            44,
            315,
            14,
            NAVY,
            &format!("累计 {} 局  ·  升级 {} 次", p.plays, p.upgrades),
        );
        let max = p.outcomes.iter().max().copied().unwrap_or(0).max(1);
        self.fill(230, 309, 524, 1, 0xdfe8f1);
        for (i, n) in p.outcomes.iter().enumerate() {
            let i = i as i32;
            let x = 233 + i * 44;
            let h = (n * 110 / max) as i32;
            let recent = i == p.outcomes.len() as i32 - 1;
            self.fill(x + 6, 309 - h, 24, h, if recent { MINT } else { 0x84afd9 });
            self.label(x - 1, 288 - h, 12, NAVY, &n.to_string());
            self.label(x + 7, 316, 12, MUTE, if recent { "最新" } else { "•" });
        }
        if p.outcomes.is_empty() {
            self.label(260, 236, 16, MUTE, "等待足够的自动操作样本");
        }
        self.label(24, 370, 18, NAVY, "技能树");
        self.label(
            110,
            374,
            14,
            MUTE,
            &format!(
                "已安装 v{}    ·    三局无风险信号且通过升级后解锁末级",
                p.version
            ),
        );
        for (i, (skill, info, on)) in p.skills.iter().enumerate() {
            let x = 24 + (i as i32) * 258;
            if i < 2 {
                self.fill(x + 236, 439, 22, 3, 0x94adbf)
            }
            self.fill(x, 407, 236, 68, if *on { 0xd6f4eb } else { 0xe1e9f1 });
            self.fill(x, 407, 5, 68, if *on { MINT } else { 0x96a9bc });
            self.label(x + 17, 415, 18, if *on { MINT } else { MUTE }, skill);
            self.label(x + 17, 444, 14, MUTE, info);
            self.label(
                x + 171,
                418,
                14,
                MUTE,
                if *on { "已达成" } else { "未解锁" },
            );
        }
        self.label(26, 491, 15, NAVY, &format!("复盘建议     {}", p.lesson));
        self.label(
            26,
            522,
            15,
            MUTE,
            &format!(
                "最近实验     {}",
                if p.experiment.is_empty() {
                    "还没有已记录的实验"
                } else {
                    &p.experiment
                }
            ),
        );
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dashboard;
        if !ptr.is_null() {
            if msg == WM_PRINTCLIENT && wp != 0 {
                Canvas(wp as HDC).draw(&*ptr);
                return 0;
            }
            if msg == WM_PAINT {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                Canvas(dc).draw(&*ptr);
                EndPaint(hwnd, &ps);
                return 0;
            }
            if msg == WM_KEYDOWN || msg == WM_LBUTTONUP {
                if msg == WM_KEYDOWN && wp == 27 {
                    DestroyWindow(hwnd);
                    return 0;
                }
                let d = &mut *ptr;
                let n = d.pages.len().max(1);
                let x = lp as i16 as i32;
                let y = (lp >> 16) as i16 as i32;
                if msg == WM_KEYDOWN && wp == 82 {
                    d.fits = false;
                    d.research = !d.research;
                    d.stars = false;
                } else if d.research
                    && ((msg == WM_KEYDOWN && wp == 80)
                        || (msg == WM_LBUTTONUP
                            && (493..776).contains(&x)
                            && (401..541).contains(&y)))
                {
                    d.fits = !d.fits;
                } else if d.research && msg == WM_KEYDOWN && (49..=52).contains(&wp) {
                    d.round = wp - 49;
                } else if d.research
                    && msg == WM_LBUTTONUP
                    && (41..458).contains(&x)
                    && (195..338).contains(&y)
                {
                    d.round = ((x - 41) / 107) as usize;
                } else if msg == WM_KEYDOWN && wp == 9 {
                    d.research = false;
                    d.stars = !d.stars
                } else if d.stars && msg == WM_LBUTTONUP {
                    if let Some(i) = (0..n).find(|&i| {
                        let (a, b) = star_pos(i, n);
                        (x - a).abs() < 55 && (y - b).abs() < 50
                    }) {
                        d.selected = i
                    }
                } else if msg == WM_LBUTTONUP && (94..131).contains(&y) && x >= 24 {
                    let tab = ((x - 24) / tab_step(n)) as usize;
                    if tab < n {
                        d.selected = tab;
                    }
                } else if msg == WM_KEYDOWN {
                    if wp == 37 {
                        d.selected = (d.selected + n - 1) % n
                    }
                    if wp == 39 {
                        d.selected = (d.selected + 1) % n
                    }
                }
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
pub(super) fn show(actor: String, pages: Vec<Page>) -> Result<isize> {
    open(actor, pages, false)
}
pub(super) fn open(actor: String, pages: Vec<Page>, stars: bool) -> Result<isize> {
    open_view(actor, pages, stars, false)
}
pub(super) fn open_view(
    actor: String,
    pages: Vec<Page>,
    stars: bool,
    research: bool,
) -> Result<isize> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("pet-growth".into())
        .spawn(move || unsafe {
            let mut d = Box::new(Dashboard {
                actor,
                pages,
                selected: 0,
                stars,
                research,
                round: 0,
                fits: false,
            });
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            let class = WNDCLASSW {
                hInstance: GetModuleHandleW(null()),
                lpszClassName: w!("Haiyue.Growth"),
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            RegisterClassW(&class);
            let mut r = RECT {
                left: 0,
                top: 0,
                right: WIDTH,
                bottom: HEIGHT,
            };
            AdjustWindowRect(&mut r, style, 0);
            let hwnd = CreateWindowExW(
                0,
                class.lpszClassName,
                if research {
                    w!("海月 · 陪玩研究中心")
                } else {
                    w!("海月 · 陪玩成长中心")
                },
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                r.right - r.left,
                r.bottom - r.top,
                null_mut(),
                null_mut(),
                class.hInstance,
                null(),
            );
            if hwnd.is_null() {
                return;
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *d as *mut Dashboard) as isize);
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            let _ = tx.send(hwnd as isize);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if IsWindow(hwnd) != 0 {
                DestroyWindow(hwnd);
            }
        })?;
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .context("无法打开成长中心")
}

#[cfg(test)]
pub(super) fn capture(actor: String, pages: Vec<Page>) -> Result<()> {
    capture_mode(actor, pages, false)
}
#[cfg(test)]
pub(super) fn capture_mode(actor: String, pages: Vec<Page>, stars: bool) -> Result<()> {
    capture_view(actor, pages, stars, None)
}
#[cfg(test)]
pub(super) fn capture_view(
    actor: String,
    pages: Vec<Page>,
    stars: bool,
    file: Option<&str>,
) -> Result<()> {
    let pages_label = pages[0].name.clone();
    let hwnd = open_view(actor, pages, stars, file.is_some())? as HWND;
    std::thread::sleep(std::time::Duration::from_millis(450));
    unsafe {
        if file.is_some_and(|p| p.ends_with("profile.png")) {
            SendMessageW(hwnd, WM_KEYDOWN, 80, 0);
        }
        let dc = GetDC(hwnd);
        let mem = CreateCompatibleDC(dc);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = WIDTH;
        info.bmiHeader.biHeight = -HEIGHT;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ensure!(!bits.is_null());
        let old = SelectObject(mem, bmp);
        SendMessageW(hwnd, WM_PRINTCLIENT, mem as usize, 0);
        GdiFlush();
        let mut bytes =
            std::slice::from_raw_parts(bits as *const u8, (WIDTH * HEIGHT * 4) as usize).to_owned();
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(hwnd, dc);
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        ensure!(bytes[0..3] == if stars { [9, 23, 39] } else { [21, 40, 65] });
        let mut png = png::Encoder::new(
            File::create(if let Some(file) = file {
                file
            } else if stars {
                "evidence/h15a/stars.png"
            } else if pages_label == "前线训练场" {
                "evidence/h13-arena-growth.png"
            } else if pages_label == "水果忍者" {
                "evidence/h12-fruit-growth.png"
            } else {
                "evidence/h12-race-growth.png"
            })?,
            WIDTH as u32,
            HEIGHT as u32,
        );
        png.set_color(png::ColorType::Rgba);
        png.write_header()?.write_image_data(&bytes)?;
    }
    Ok(())
}
