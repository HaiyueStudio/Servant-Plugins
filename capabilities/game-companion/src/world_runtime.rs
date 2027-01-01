fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":NAME,"aliases":ALIASES,"controls":"方向键或拖动 / 空格暂停 / F2 接管 / F3 初始策略","modes":true,"adaptive":false,"tactical":false}],"help":"玩家操作优先，F2 手动接管，F3 切回初始策略。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "{} · {} {} / {} · 玩家 {} 帧 · {} 秒 · 策略 {:?} · {}",
        NAME,
        if GAME == "gravity-maze" {
            "路径"
        } else if GAME == "ink-pinball" {
            "得分 / 剩球"
        } else {
            "得分 / 生命"
        },
        s["count"],
        s["total"],
        s["human"],
        s["elapsed"],
        b.weights,
        if GAME == "gravity-maze" {
            format!("制动 {} 帧 · 跌落 {}", s["brakes"], s["falls"])
        } else if GAME == "ink-pinball" {
            format!(
                "发球 {} · 挥板 {} · 回弹 {}",
                s["launches"], s["flips"], s["returns"]
            )
        } else {
            format!(
                "规避 {} 帧 · 预瞄 {} · HP {} · 首领 {} · 击破 {} · 激光 {}/{}",
                s["evades"],
                s["lead"],
                s["health"],
                s["boss"],
                s["cleared"],
                s["laserHits"],
                s["beams"]
            )
        }
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    let grid = GAME == "gravity-maze";
    let full = std::env::args().nth(1).as_deref() == Some("--selftest");
    if GAME == "ink-pinball" {
        b.wait_for(48, |s| {
            s["complete"] == true
                || (s["elapsed"].as_f64().unwrap_or_default() >= 12.
                    && s["flips"].as_u64().unwrap_or_default() > 0
                    && s["count"].as_u64().unwrap_or_default() > 0)
        })?;
        let s = &b.state;
        ensure!(
            s["schema"] == "pet.world/v1"
                && s["auto"].as_u64().unwrap_or_default() > 40
                && s["flips"].as_u64().unwrap_or_default() > 0
                && s["count"].as_u64().unwrap_or_default() > 0
                && s["total"].as_u64().unwrap_or_default() > 0,
            "弹球验收失败 {s}"
        );
        return Ok(
            json!({"completed":true,"moves":s["count"],"frames":s["frames"],"validation":{"seconds":s["elapsed"],"flips":s["flips"],"returns":s["returns"],"total":s["total"]}}),
        );
    }
    let passed =
        |s: &Value| s["complete"] == true || (!full && s["count"].as_u64().unwrap_or(0) >= 6);
    let long = full && std::env::args().nth(2).as_deref() == Some("--endurance");
    b.wait_for(if grid || long { 170 } else { 26 }, |s| {
        (grid && passed(s))
            || (!grid && s["elapsed"].as_f64().unwrap_or(0.) >= if long { 90. } else { 12. })
    })?;
    let s = &b.state;
    ensure!(s["schema"] == "pet.world/v1" && s["auto"].as_u64().unwrap_or(0) > 40);
    if grid {
        ensure!(passed(s) && s["falls"] == 0, "Rapier failed {s}")
    } else {
        ensure!(
            s["complete"] == false
                && s["count"].as_u64().unwrap_or(0) > 0
                && s["total"].as_u64().unwrap_or(0) > 0,
            "战斗未得分 {s}"
        )
    }
    Ok(
        json!({"completed":true,"moves":s["count"],"frames":s["frames"],"experience":s["experience"],"validation":{"won":grid&&s["complete"]==true,"seconds":s["elapsed"],"total":s["total"],"falls":s["falls"],"brakes":s["brakes"],"evades":s["evades"],"lead":s["lead"],"health":s["health"]}}),
    )
}
