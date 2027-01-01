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

## 00:35 窗口助手与桌宠异步任务

- Servant 152314c 给扩展验收增加 --until-idle，用真实宿主验证录屏从活动状态回到空闲。宿主 release 测试 75 通过、21 忽略。日志见 Servant/.git/p08tests2.log。
- Servant-Plugins 的工具包升至 0.2.0。GUI 和桌宠共用子进程，支持选窗后框选区域、可调帧率和时长、提前停止并保存、状态查询、撤销未使用授权、凭据单次使用和最多六项的表单预检及写入核对。录制期间检查发起进程，发起进程异常退出会放弃未完成录制。独立程序入口和命令见 P08.md。
- 仅用独立临时数据、合成窗口和合成项目。tools/check.ps1 -Readers 验证独立桌面表单的实际授权、撤销、后台录屏与提前停止，桌宠通过真实安装包完成截图、录屏、填写和点击。测过 212×154 的 PNG 和 AVI 裁剪、FFmpeg 解码 40 个变化帧、12 fps 的 24 帧、早停后索引完整。尺寸更改、录制发起进程被杀、目标不响应、过期、错用、重放、同名、只读和密码字段等负例通过。多字段运行途中失败不能自动回滚，区域为像素位置，截图前仍在内存读取整个目标窗口。最终打包回归见 .git/qa08r-final.log。MCP 本地项目模拟、工具单测 3 项及 Lerna 的 39 个工作区回归通过，见 .git/p08r2.log。
- dist/catalog.json 已更新，37 项，未推送或发布，首轮的隔离预览保持原版。阶段性合并预览时再从仓库根目录运行 tools/preview.ps1，避免每轮都复制游戏包。
- 下一轮优先做 Office 生成质量。当前 apps/Office.cs 使用系统 .NET Framework 压缩和 XML 写入。建议补全 CSV 引号与多行、编号前导零、金额和日期格式，以及建议书或周报与预算模板。在临时目录中用 python-docx 与 openpyxl 独立读回结果。后续再增加本地选文件、限定授权、另存副本的编辑操作。继续推进项目授权 UI、形象父子生命周期以及陪玩策略学习的效果对照。
- 复测环境从 D:/HaiyueStudio/Pet 设置 CARGO_HOME 为 .tools/cargo 的绝对路径、RUSTUP_HOME 为 .tools/rustup 的绝对路径、PATH 前置 CARGO_HOME/bin、CARGO_NET_OFFLINE=true。切到 ../Servant-Plugins/capabilities/toolbox 后运行 ./tools/build.ps1 和 ./tools/check.ps1 -Readers。项目桥执行 python -X utf8 tools/projects.py。

## 00:50 办公工具生成、预览与授权编辑

- 工具包 0.3.0 已在本机打包并更新 dist/catalog.json。独立 Office 应用与桌宠共用文档、周报、会议纪要、表格、预算模板。Word 写入原生标题、清单、加粗、表格、页脚页码。Excel 增加 CSV 与 TSV 引号、多行、保留编号、日期金额百分比、筛选和冻结。预算把内置小计及合计公式和缓存值一起写入，用户输入的公式文本保持字面值。独立应用可导入 UTF-8 文件和实时预览。已查看自绘测试窗口，修复 Word 内容在截图中不显示的问题，内部预览样例在 .git/office-mode-0.png 和 .git/office-mode-4.png。
- “编辑已有文件”支持本地小型 DOCX 唯一正文片段跨文本段替换、追加段落，以及无公式单页 XLSX 现有单元格改值。操作前由用户选文件并指定修改，可直接另存副本，也可发两分钟的一次性 /tools 编辑副本 指令。核对 SHA-256 后写入作用域目录，原件不变。拒绝文件变化、超时、重复和未经授权的路径。新旧窗口授权与文档授权共用本机 DPAPI 管理，不同授权用途分开。具体限制写入 P08.md。副本可能保留旧字符串与元数据。只处理可信文件，不宣称通用 Office 兼容或脱敏。
- 本轮所有用例均使用临时生成数据和自有窗口。npm run check:office 使用真实安装包和宿主及独立 GUI，python-docx 和 openpyxl 读回五个模板。覆盖 15 项生成负例以及原件变动、撤销、过期、重复授权、宏、外部链接、DTD、异常路径、公式及保护工作表等编辑场景。未打开真实 Microsoft Office。新增工具验收脚本见 capabilities/toolbox/tools/office.py。npm test 的 39 个工作区通过，工具包严格 Clippy 校验与 MCP 收发模拟通过。详见 .git/p08-office-final.log、.git/p08-office-lerna.log、.git/p08-tool-lint.log、.git/qa08o-ci.log。
- 仍未推送或发布。上轮预览目录保持不变。建议下一阶段优先为项目消息桥增加本地可视化授权、明确收发方向、项目和角色范围、授权时效、撤销、只对指定项目开放的连接配置及安全回归，避免密钥显示在日志与命令行。不要把模拟 MCP 连接表述成 ChatGPT 桌面端官方项目连接。之后安排一轮形象插件及游戏陪玩学习回归并制作可选整合预览。

## 01:05 项目授权中心、双向收发与隔离回归

- 工具包 0.4.0 增加独立的 ServantProjects.exe 与 Projects.lnk。桌宠可用 /tools 配对项目 studio 发起五分钟的请求。用户在授权中心核对角色、本地项目和核对码，选择只收、只发或双向，时效 15 分钟到 24 小时。支持待收和待送计数、最近连接、按序确认、回执、撤销以及失效清理。详细命令在 P08.md。每个方向保留最近 100 条回执，不保留已确认正文。连接凭据和新消息正文由 Windows 当前用户 DPAPI 保护。
- 已实现可选的 MCP 单目录绑定，每次工具调用重新请求 roots/list。只保存目录指纹，不读取目录内容。目录切换、多个目录、没有目录、在途取消、撤销和超时会拒绝。该功能依赖可信客户端如实上报，不能认证 ChatGPT 项目身份。同一 Windows 用户下本机进程仍能调用管理入口。没有访问用户的真实项目、客户端、窗口或账号，未自动发送任何真实消息。
- 使用隔离配置、真实 Rust 宿主和桌面授权中心，测试请求、取消、批准、查看配置、撤销、小鲸小枫同名信箱隔离、重新授权不继承监听及旧队列清空。另用 @modelcontextprotocol/sdk 1.32.3 实际启动 stdio 客户端收发，验证工作目录切换和十秒静默超时。此外用 0.3.0 的真实旧程序写入模拟消息，0.4.0 读取和确认成功，后续新消息验证为加密存储。旧程序读不了新加密消息，不建议在同一用户目录混跑。测试依赖只在 capabilities/toolbox/target/mcp-qa。npm run check:projects、独立 Office 回归、窗口录屏和填表回归、39 个工作区、工具包 9 项 Rust 单测和严格 Clippy 通过。日志在 .git/p08-pairing-final.log、.git/p08-p-basic.log、.git/p08-p-office.log、.git/qa08p.log、.git/p08-p-lerna.log、.git/p08-p-dev.log 和 .git/p08-p-clippy.log。
- 新整合预览位于 %LOCALAPPDATA%/Servant-Preview/preview-589cff0083，含 Pet、Window、Office、Projects 四个快捷方式。已核对快捷方式、工具箱版本与宿主握手，预装小鲸、小枫、鲸屿制造和大肥鱼。日志见 .git/p08-p-preview.log。原预览不变，未改日常桌宠注册，未发布。此目录为本机隔离预览，后续勿覆盖用户在此产生的数据。
- 下轮建议优先改进小鲸、小枫形象父插件与素材包的独立安装、校验、切换、回退和停用流程，确保作用域、游戏学习数据和授权不会跟错角色。之后做陪玩学习回归和真实游戏对照，再处理 ChatGPT 官方项目接入的可行性、通用工具调用规范与运行时权限。继续避免用未经授权的个人窗口和真实项目做实验。
