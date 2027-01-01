use crate::sense::{Ability, Scene, Surface};
pub fn describe(s: &Scene) -> String {
    use crate::sense::{Objective, Role};
    if let Some(Objective::Merge {
        largest,
        empty,
        pairs,
    }) = &s.objective
    {
        let tip = if *empty <= 3 {
            "空间很紧，优先腾出空格。"
        } else {
            "尽量把最大块留在角落。"
        };
        return format!(
            "**2048**\n\n最大方块 {largest}，还有 {empty} 个空格，{pairs} 对相邻同值块。{tip}"
        );
    }
    if let Some(Objective::Blocks {
        height,
        rows,
        holes,
        piece,
    }) = &s.objective
    {
        let tip = if u16::from(*height) * 4 >= u16::from(*rows) * 3 {
            "快到顶了，优先消行。"
        } else {
            "先填平落差，避免压出新空洞。"
        };
        return format!(
            "**俄罗斯方块**\n\n当前是 {piece}，堆高 {height}/{rows} 行，下方有 {holes} 个空洞。{tip}"
        );
    }
    if let Some(Objective::Crate {
        boxes,
        placed,
        pushes,
        exits,
    }) = &s.objective
    {
        return format!(
            "**推箱子**\n\n已归位 {placed}/{boxes} 个。当前位置可向 {exits} 个方向空走，能直接往 {pushes} 个方向推箱。"
        );
    }
    if let Some(Objective::Path {
        human,
        scores,
        race,
        machine,
        exits,
    }) = &s.objective
    {
        let mode = if *race {
            "双盘竞分"
        } else {
            "共盘对弈"
        };
        let turn = if *machine { "轮到我" } else { "轮到你" };
        return format!(
            "**阡陌交通 · {mode}**\n\n{turn}。你在 ({}, {})，我在 ({:.0}, {:.0})，我周围有 {exits} 个相邻空格。你的得分 {}，我的得分 {}。",
            human[0], human[1], s.me[0], s.me[1], scores[0], scores[1]
        );
    }
    if let Some(Objective::Mahjong {
        turn,
        wall,
        rivers,
        melds,
        responding,
    }) = &s.objective
    {
        let phase = if *responding {
            "等待响应"
        } else {
            "行牌中"
        };
        let ready = if s.skill(Ability::Claim).is_some_and(|a| a.ready) {
            "我可以响应。"
        } else if s.skill(Ability::Discard).is_some_and(|a| a.ready) {
            "我可以出牌。"
        } else {
            ""
        };
        return format!(
            "**国标雀局 · 第 {} 家{phase}**\n\n牌墙剩 {wall} 张。各家牌河张数 {rivers:?}，明副露数 {melds:?}。{ready}",
            turn + 1
        );
    }
    if let Some(Objective::Table {
        balls,
        turn,
        moving,
    }) = &s.objective
    {
        let game = if s.game == "pool3-v1" {
            "3D台球"
        } else {
            "台球"
        };
        let state = if *moving {
            "球还在滚动"
        } else if s.skill(Ability::Shoot).is_some_and(|a| a.ready) {
            "我可以出杆"
        } else {
            "等待出杆"
        };
        let nearest = balls
            .iter()
            .map(|&p| s.distance(p))
            .min_by(f32::total_cmp)
            .map(|d| format!("最近的目标球相距 {d:.0}。"))
            .unwrap_or_default();
        return format!(
            "**{game} · {turn}P 回合**\n\n{state}。母球在 ({:.0}, {:.0})，还剩 {} 颗目标球。{nearest}",
            s.me[0],
            s.me[1],
            balls.len()
        );
    }
    if let Some(Objective::Ink {
        black,
        size,
        remaining,
        delay,
        waiting,
    }) = &s.objective
    {
        let status = if *remaining == 0 {
            "已经铺满。".to_owned()
        } else if *waiting {
            "等你续笔或调整路线。".to_owned()
        } else {
            format!("白笔间隔约 {delay} 毫秒。")
        };
        return format!(
            "**墨白双生 · {size} × {size}**\n\n墨笔在第 {} 行第 {} 列，白笔在第 {:.0} 行第 {:.0} 列，还剩 {remaining} 格。{status}",
            black[1] + 1,
            black[0] + 1,
            s.me[1] + 1.,
            s.me[0] + 1.
        );
    }
    if let Some(r) = &s.rally {
        let direction = if r.velocity[0] > 0. {
            "球向我方移动"
        } else if r.velocity[0] < 0. {
            "球向对方移动"
        } else {
            "等待发球"
        };
        return format!(
            "**乒乓球 · 第 {} 步**\n\n{}，球在 ({:.0}, {:.0})，速度 {:.0} 像素/秒。我方球拍纵坐标 {:.0}，对方 {:.0}。{}",
            s.tick,
            direction,
            r.ball[0],
            r.ball[1],
            r.velocity[0].hypot(r.velocity[1]),
            s.me[1],
            r.opponent[1],
            if s.skill(Ability::Return).is_some_and(|x| x.ready) {
                "准备接球。"
            } else {
                "等待回球。"
            }
        );
    }
    let (game, unit) = match s.game.as_str() {
        "tank-v1" => ("铁甲前线", "像素"),
        "fps-v1" => ("前线交锋", "米"),
        _ => ("潮汐栈桥", "像素"),
    };
    let terrain = s
        .terrain
        .iter()
        .filter(|z| z.kind != Surface::Floor)
        .min_by(|a, b| {
            let d = |z: &crate::sense::Zone| {
                s.distance([
                    s.me[0].clamp(z.bounds[0], z.bounds[2]),
                    s.me[1].clamp(z.bounds[1], z.bounds[3]),
                ])
            };
            d(a).total_cmp(&d(b))
        })
        .map_or_else(
            || "附近没有已知障碍".to_owned(),
            |z| {
                let name = match z.kind {
                    Surface::Gap => "断桥",
                    Surface::Water => "水面",
                    Surface::Wall if s.game == "fps-v1" => "掩体",
                    Surface::Wall => "钢墙",
                    Surface::Brick => "砖墙",
                    Surface::Floor => "地面",
                };
                format!("最近的{name}在 ({:.0}, {:.0})", z.bounds[0], z.bounds[1])
            },
        );
    let enemy = s.nearest().map_or_else(
        || "未发现敌人".into(),
        |e| {
            let dx = e.at[0] - s.me[0];
            let dy = e.at[1] - s.me[1];
            let dir = if dx.abs() > dy.abs() {
                if dx < 0. { "左" } else { "右" }
            } else if dy < 0. {
                "上"
            } else {
                "下"
            };
            format!(
                "发现 {} 名敌人，最近的在{dir}方 {:.1} {unit}，剩余 {} HP{}",
                s.enemies.len(),
                s.distance(e.at),
                e.hp,
                if e.windup.is_some() {
                    "，正在出招"
                } else {
                    ""
                }
            )
        },
    );
    let skills = [
        (Ability::Strike, "攻击"),
        (Ability::Guard, "格挡"),
        (Ability::Jump, "跳跃"),
        (Ability::Roll, "翻滚"),
        (Ability::Fire, "开火"),
        (Ability::Reload, "换弹"),
    ]
    .iter()
    .filter_map(|(id, label)| {
        s.skill(*id)
            .map(|k| format!("{label}{}", if k.ready { "可用" } else { "暂不可用" }))
    })
    .collect::<Vec<_>>()
    .join("、");
    let support = if let Some(Objective::Support { role, .. }) = &s.objective {
        match role {
            Role::Cover => "你在推进，我掩护另一侧。",
            Role::Lead => "你守住阵地，我先去拦截。",
            Role::Rescue => "有敌人靠近你了，我来支援。",
            Role::Base => "基地告急，我先回防。",
        }
    } else {
        ""
    };
    format!(
        "**{game} · 第 {} 步**\n\n{enemy}。{terrain}。{skills}。{support}",
        s.tick
    )
}
