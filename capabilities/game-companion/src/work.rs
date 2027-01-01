//! Local activity classification. This controls only the animation.
pub fn coding(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    let s = lower.split_whitespace().collect::<String>();
    if [
        "不要写代码",
        "不用写代码",
        "别写代码",
        "无需代码",
        "不写代码",
        "只解释",
        "仅解释",
        "不要实现",
        "nocode",
        "don'twritecode",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return false;
    }
    if ["/code ", "/code\n"]
        .iter()
        .any(|k| lower.trim_start().starts_with(k))
    {
        return true;
    }
    let action = [
        "写",
        "实现",
        "开发",
        "编程",
        "编码",
        "重构",
        "补全",
        "改造",
        "修复",
        "修一下",
        "修改",
        "优化",
        "完善",
        "生成",
        "新建",
        "编译",
        "做个",
        "做一个",
        "帮我做",
        "加个",
        "添加",
        "构建",
        "接入",
        "移植",
        "调试",
        "编写",
        "write",
        "implement",
        "refactor",
        "debug",
        "build",
        "fix",
        "code me",
        "create",
    ];
    let target = [
        "代码",
        "脚本",
        "函数",
        "编程",
        "程序",
        "测试",
        "算法",
        "bug",
        "报错",
        "接口",
        "组件",
        "插件",
        "游戏",
        "页面",
        "网站",
        "类库",
        "工具链",
        "着色器",
        "渲染器",
        "命令行",
        "数据库",
        "单测",
        "模块",
        "动画工具",
        "code",
        "script",
        "function",
        "class ",
        "game",
        "app ",
        "website",
        "api",
        "test",
        "python",
        "rust",
        "typescript",
        "javascript",
        "c++",
        "c#",
        "sql",
        "shader",
    ];
    if [
        "写码",
        "改代码",
        "敲代码",
        "编程实现",
        "修bug",
        "debug ",
        "写单测",
    ]
    .iter()
    .any(|k| lower.contains(k))
    {
        return true;
    }
    let matches = |keys: &[&str]| {
        keys.iter()
            .any(|key| lower.contains(key) || s.contains(key))
    };
    matches(&action) && matches(&target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_cues_only_for_code_requests() {
        for q in [
            "帮我写一个 Rust 函数",
            "好好思考，完善渲染器",
            "实现角色动画工具",
            "写一个脚本",
            "请修复这个 bug",
            "/code 小助手",
            "Write a Python script",
            "Build a game",
            "refactor this function",
        ] {
            assert!(coding(q), "{q}");
        }
        for q in [
            "讲个笑话",
            "请解释这段代码",
            "不要写代码，帮我分析脚本",
            "游戏怎么玩",
            "如何看懂代码",
            "小枫，写一首诗",
            "晚上做个蛋糕",
            "no code, explain the algorithm",
        ] {
            assert!(!coding(q), "{q}");
        }
    }
}
