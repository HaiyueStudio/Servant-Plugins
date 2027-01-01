# P08 本地迭代日志

北京时间 2027-01-02 00:05 至 08:05。线程内本机心跳 ID 078fb5fa-5f3b-44ac-b5ef-2330a0f4e556。结束后删除心跳并汇总。任务以最新用户要求为准。使用独立临时目录进行桌面测试，未经具体授权不取用真实窗口或外发内容。

- 基线 Servant-Plugins 131a783，Servant 内核为同级独立仓库。无需改动 Games 源码。角色只做小鲸、小枫，保持兼容。
- 00:11 已实现 capabilities/toolbox 的 Rust /tools 扩展和两个 C# 桌面程序，通过单次 JSON 进程调用。宿主已实测文档、表格、控件列表、填写、点击、窗口截图与五秒无声录像。处理 Office 关系 URI、测试窗口显示问题。独立格式读回验证正在执行。
- 后续重点为形象插件与素材包的父子契约、受项目授权限制的 ChatGPT 消息桥、工具调用可靠性与更丰富的个人助理操作、持续优化陪玩算法和长期学习。每轮记录实测结果及具体遗留事项。不得依赖 ChatGPT 私有接口、内部数据库或直接采集整个桌面。
- 工程环境为 Windows PowerShell 7 和 Node 24，Rust 使用 D:\HaiyueStudio\Pet\.tools 下 cargo 与 rustup。构建脚本及桌面宿主位置见 capabilities/toolbox/tools。

## 00:19 第一轮预览

- 已完成 [P08 首轮使用与验证指南](P08.md)。本地预览为 %LOCALAPPDATA%/Servant-Preview/preview-44e686f20f，包含 Pet.lnk、Window.lnk、Office.lnk 和 Start.ps1。没有改动日常桌宠注册或外部发布。预览使用 LOCALAPPDATA 的独立子目录，非安全沙箱。
- 用真实 HaiyuePet.exe 在临时目录加载工具包。Word、Excel、截图、录像均通过独立读回，FFmpeg 检查 40 帧。仅在测试窗执行填写和按钮点击。已测授权码防重复、防错用、可执行文件变动拒绝。日志在 .git/qa08.log。Python 验收依赖已装入 capabilities/toolbox/target/qa。
- 双向本地 MCP 工具通过 tools/projects.py，含持续监听、确认、授权撤销和禁止命令注入。还不能直接绑定 ChatGPT 桌面项目。官方资料链接在 P08.md。项目指纹和真实连接待做，未经用户指定项目授权不要访问或发送真实聊天。
- 宿主新增 src/appearance.rs，支持父级声明与子包差异速率。packages/appearance-hya/check.ps1 从独立目录实测小鲸→小枫→小鲸，DX12 呈现 8 帧。父插件与子绑定可分别移除。宿主 release 单元测试 75 通过 21 忽略。npm test 39 个工作区通过。
- 鲸屿制造 1.2.0 加入沟边等待、跟随滞回与实时节奏，64 种赛道 × 3 档节奏测试通过。大肥鱼 1.1.0 新增单步帮助、撤销和留出玩家时间。两个生成模板与工作区一致，npm run check:p07 已通过，包括真实宿主、控制器、原版 WebGPU 和卸载，详见 .git/p08play.log。dist/p07 保留正式旧目录，dist/catalog.json 是预览版。
- 下轮建议先做窗口工具可靠性与录屏体验，修复窗口 UI 阻塞、增加停止与时长选择、明确空白截图和 DPI 限制、加强 Computer Use 逐步授权；再做 Office 模板和编辑、桥接授权 UI、形象提供者生命周期和更多陪玩效果对照。新开发按测试发现调整。工具包当前只在本地分发，线上 setup 与通用发行流程尚未接纳 tools，不能将预览当作正式发行。
- 不要因某一轮通过就提前停止八小时计划。继续记录阶段证据，截止时完成汇总并停掉本次心跳。工作电脑的本地时间是 Asia/Shanghai，设备离线时不要将漏过的时段算作实际工作。工具中不要显示密钥。后续若有新用户指令以最新指令为准。
