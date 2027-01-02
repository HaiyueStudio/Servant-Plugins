# P02 与 P03 · 插件 SDK 和游戏分发

新版桌面工具调用请参阅 [P08 本地工具接口](TOOLS.md)。

以下内容记录 P02/P03 的协议及历史验收。正式源与新增原生驱动见 [P04](../../P04.md)。

## P02 交付约定

插件通过 npm Workspaces 注册。仓库使用 independent 版本，每个插件必须有独立的私有包名、三段数字版本、servant 声明、validate、test、build。SDK 自身是开发工具，不进入发行目录。

- [index.mjs](index.mjs) 导出 descriptor、checkArcade、safePath、manifest。构建时由 [validate.mjs](../../tools/validate.mjs) 和 [manifest.mjs](../../tools/manifest.mjs) 调用。
- [session.mjs](session.mjs) 提供已审核的本机陪玩服务测试客户端。使用 JSON-RPC 2.0 的逐行消息，握手校验协议和权限。仅用于测试，不能用来启动网上取得的未知程序。
- [pack.ps1](../../tools/pack.ps1) 按确定顺序和统一时间戳写 ZIP，逐项重读比对 SHA-256。每个包有同名 .zip.manifest.json 文件。形象和原生扩展保留宿主原有目录要求，游戏 ZIP 同时携带 manifest.json。catalog.json 的 format 为 1，列出描述字段、file、bytes、sha256。目录中的 ZIP 摘要覆盖内嵌清单。
- 修改版本用 `npm run version:plugin -- @servant/game-pong 1.0.1`。整套发布前执行 `npm run pack:plugins`，使用目录列出的文件，同目录旧 ZIP 不会被自动分发。

| 类型 | runtime | contract | 入口 |
| --- | --- | --- | --- |
| avatar | hya | avatar/v1 | avatar.json |
| capability | native | desktop.extension/v1 | dist/<name>.exe |
| game | arcade | game.session/v1 | 游戏虚拟路径的 index.html |
| game | kit | game.kit/v1 | kit.json |
| game | provider | game.session/v1 | provider/plugin.json |

每个清单包含 api、kind、id、name、version、runtime、entry、contract、requires 以及 files。files 以包内根目录为基准，每项提供 path、bytes、sha256。游戏另外有 title 和 driver，依赖 play/adapters-v1。参考 [Pong 声明](../../games/pong/package.json)。

## P03 分发边界

- 16 个 WebView2 游戏的入口、实际游戏代码和资源分别放在 games 下各自的 content 目录。陪玩程序只内嵌共享页面和脚本。运行时按驱动 ID 和入口配对，载入当前包时逐文件核验，使用内存映射表处理请求，未列入映射的路径不能读取本地文件。URL 继续使用原有前缀，铁甲前线用根路径。
- 同一驱动的脚本、关卡、美术、控制逻辑可以单独更新。原生驱动、动作语义、训练逻辑和可用游戏目录仍由 game-partner 管理。新增全新协议的游戏需实现对应驱动，或使用现有第三方提供方接口。SDK 测试会检查每款街机与 Rust 驱动的对应关系。
- 11 个 kit 是原生自主开发模板。各工作区可以单独编译对应的 Cargo 目标，源码、引擎和资源仍在 game-companion 内共享。整套构建只编译一遍并固定运行时和模板摘要。更新原生程序或模板内容需与对应的 play 构建一起发布。先安装游戏包，再使用 `/play 自主开发陪玩插件 魔方实验室` 等命令，在菜单审查候选。
- orbital-relay 是独立示例提供方，分发版本和内部服务版本分开。下载后在陪玩菜单的本机安装入口审查权限。外层分发清单与提供方的两文件目录分离。研发用旧版 relay-classic 仍保留在源码树。
- 管理工具不会运行下载包内的安装脚本。原生程序的授权、生成候选、策略升级和已批准运行时仍由原有流程管理。移除模板不会撤销已批准的候选，也不会清空策略或角色记忆。

## 目录与生命周期

从本地绝对路径、HTTPS 或仅供测试的回环 HTTP 连接 catalog.json。安装指令见[根目录说明](../../README.md#安装游戏)。Connect 需要独立获得的可信目录摘要，只保存核验过的目录快照。下载仅使用该目录所在文件夹和推导出的 ZIP 文件名，禁止重定向。分发方应保留旧版本，发布新目录时另行发放新的可信摘要。当前没有托管更新源、在线签名或自动订阅。

当前 Windows 用户共享已下载资源。状态在 `%LOCALAPPDATA%\HaiyuePet\adapters` 下。source.json 记录来源，state.json 记录每个游戏的 active 和 previous，releases 下以 ZIP 摘要分目录保存。写入串行化，先暂存、检查大小和摘要、过滤危险路径及重复成员、校验清单与文件，再原子替换状态。升级必须是同一驱动的更高版本。回退校验后交换两个版本，可离线执行。卸载从索引移除并清理对应资源，进程占用导致清理失败时会告警。

管理命令可以从聊天或 PowerShell 调用。聊天只接受短名，无法更改下载源。脚本入口为解压目录下的 play/tools/adapters.ps1，支持 Connect、Available、List、Install、Upgrade、Rollback、Verify、Uninstall。切换前请结束对局和训练。日常升级保留游戏 ID 和已有档案。版本号与资源分别核验，管理员仍需信任发行方和本地 Windows 账户。

## 验收门槛

| 根目录命令 | 通过条件 |
| --- | --- |
| `npm test` | 校验全部工作区、SDK 负例、HYA 绑定、驱动与资源、默认 Rust 测试 |
| `npm run pack:plugins` | 为 32 个插件产出完整 ZIP、清单和索引，陪玩 ZIP 无游戏资源包 |
| `npm run check:build` | 单独构建 Pong、魔方实验室和轨道接力，比对本机同一工具链下全量构建的 ZIP 摘要，检查陪玩基础包文件列表 |
| `npm run check:integrity` | 拒绝错误摘要、越界路径、重名文件、损坏资源、错误驱动、重复升级和无历史回退 |
| `npm run check:host` | 临时宿主完成形象和陪玩联调，空安装只装 Pong 可玩，卸载后不可启动 |
| `npm run check:delivery` | 本机 HTTP 提供两个真实 Pong 包，损坏升级保持可玩，升级和回退后重新开局，回退与卸载不下载 |
| `npm run check:games` | 安装并核验 28 包，15 款通过宿主连续 12 次手柄状态检查，阡陌交通真实落子和回合交还，11 套模板可见，提供方通过原生检查，最后清空测试安装 |

联调需要交互式 Windows 桌面。脚本使用临时档案，日志标出路径。测试覆盖开局与代表性回合，未自动打完整场或验证每款游戏的胜率。

### Windows 工作来源离线预检

运行 `node packages/plugin-sdk/feed.mjs <发行目录> [单页结果.json ...]`。只读检查两个文件、Windows x64 入口、零权限单服务清单、卡片、证据和压缩 JSON 帧大小。不会运行插件或验证实际握手。证据使用稳定的不透明标识，例如 `msg-opaque`。修正已发布数据时要提升 revision。同一页最多 256 项，同一帧含换行最多 256 KiB。分页快照扩展的元数据由宿主验证，传给预检的是去掉分页元数据的单页结果。SDK 对数字采用 JavaScript 安全整数范围。此清单独立于工作区 descriptor 和桌面扩展注册记录。

[Windows 第三方桌面扩展打包、注册与只读采集器接入](WINDOWS.md)
