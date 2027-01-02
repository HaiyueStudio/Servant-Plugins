# Servant Plugins

[Servant 桌宠内核](https://github.com/HaiyueStudio/Servant) 的官方插件工作区。npm Workspaces 管理依赖，Lerna 10.1.3 按包调度。Rust 能力扩展使用 Cargo 构建，形象包由 HYA、PNG 和清单组成。使用插件时无需安装 Node.js 或 Lerna。

| 工作区 | 插件 ID | 内容 |
| --- | --- | --- |
| [@servant/toolbox](capabilities/toolbox) | tools | 独立桌面工具、无界面调用和项目消息桥 |
| [@servant/appearance-hya](packages/appearance-hya) | servant.hya | HYA 形象父插件、素材包安装和回退 |
| [@servant/game-companion](capabilities/game-companion) | play | Windows 陪玩扩展、共用运行时、策略研究和学习 |
| [@servant/avatar-whale](avatars/whale) | haiyue.whale | 小鲸 |
| [@servant/avatar-maple](avatars/maple) | haiyue.maple | 小枫 |
| [@servant/avatar-swordsman](avatars/swordsman) | haiyue.swordsman | 凛 |
| [@servant/game-*](games) | game.<短名> | 16 个 WebView 游戏、四个独立原生驱动（潮汐救援、谷外之光、鲸屿制造、大肥鱼）、11 个开发套件和 1 个提供方 |
| [@servant/plugin-sdk](packages/plugin-sdk) | 开发工具 | Manifest v1、资源协议、[工具调用客户端](packages/plugin-sdk/TOOLS.md) 和 game.session 测试客户端 |

## P09 连接 ChatGPT 桌面工作会话

[首次连接、收发与验收](P09.md) · 本地工具箱 0.23.0 增加按账号、工作目录和会话编号授权的 Codex 工作会话入口。普通云端 ChatGPT 聊天不在此接口范围内。

## P08 本地开发预览

[桌面工具、项目消息桥与形象插件指南](P08.md) · [安装与验收摘要](P08-acceptance.md) · [逐轮进展](P08-progress.md)

预览仅包含小鲸、小枫、三款原生游戏适配器和日常桌面工具。已有完整本机构建时，npm run pack:preview 生成离线安装包，npm run check:preview 测试安装和独立使用。此预览未发布。

## P07 游戏探索与协作学习

[开发、使用和验收指南](P07.md) · 大肥鱼 1.0.0、鲸屿制造 1.1.0 和陪玩基础包 0.46.0。运行 npm run workbench 后可生成候选或逐帧调试。当前共有 32 个游戏包，其中 4 个使用独立驱动。

## P06 双人游戏与开发工作台

[源码理解、候选修复与独立发行](P06.md) · [真实对局记录](P06-acceptance.md)

已安装 play 0.44.0 的用户可以直接更新目录，安装鲸屿制造的双人潮汐赛道。

~~~text
/play 更新目录
/play 安装游戏 whale-maker
/play 自迭代游戏 鲸屿制造
/play 陪我玩鲸屿制造
~~~

启动工作台可运行 npm run workbench。使用 A、D 移动，按住空格跳过缺口并跃起触旗。

## P05 独立插件开发与迭代

[开发向导、迁移范围与发布验收](P05.md) · [验收记录](P05-acceptance.md)

安装最新版陪玩扩展后，在桌宠中使用以下指令。

```text
/play 安装游戏 valley-of-light
/play 自迭代游戏 谷外之光
/play 陪我玩谷外之光
```

开发者可运行 `npm run wizard` 创建独立 Rust 驱动，或从可信游戏规则生成候选。旧 SDK 可从 capabilities/game-companion/tools/pack-game-sdk.ps1 导出。

## 在线安装

正式源为 [Servant-Plugins 的 GitHub Releases](https://github.com/HaiyueStudio/Servant-Plugins/releases)。仓库为私有，需有读取权限。请使用 Windows x64、WebView2、PowerShell 7.4+ 和已登录的 Git Credential Manager。请从可信的仓库检出目录运行以下命令。

```powershell
pwsh -NoProfile -File ./capabilities/game-companion/tools/setup.ps1
```

首次安装会验证签名、下载并注册陪玩扩展。在 Servant 右键打开游戏陪玩菜单的「插件中心」，或输入 `/play 插件中心`。也可以直接运行 `./capabilities/game-companion/tools/center.ps1`。中心展示签名目录、版本和状态，可以搜索、安装、升级、回退和卸载游戏，添加形象，或切换陪玩扩展版本。

```text
/play 更新目录
/play 安装游戏 tide-rescue
/play 训练游戏 潮汐救援
/play 陪我玩潮汐救援
/play 停止陪玩
/play 开启自动更新
```

可选的自动更新仅作用于已安装的签名游戏和独立驱动。手动回退后暂停该游戏的自动升级。详见 [P04 发行、更新和独立游戏开发](P04.md)。

## 安装游戏

从已审核的发行目录取出当前版本的 play ZIP，解压至持久目录。以下例子在仓库根目录执行，使用本地构建的目录和摘要。日常使用只需要安装一次陪玩扩展。游戏按需下载，聊天管理命令需要 PATH 中能找到 PowerShell 7.4+ 的 pwsh.exe。

```powershell
$catalog = (Resolve-Path ./dist/catalog.json).Path
$release = (Get-Content $catalog -Raw | ConvertFrom-Json).plugins | Where-Object id -eq play
$install = Join-Path $env:LOCALAPPDATA "Servant-Plugins/$($release.version)"
Expand-Archive -LiteralPath "./dist/$($release.file)" -DestinationPath $install
& "$install/play/tools/register.ps1" Install
& "$install/play/tools/adapters.ps1" Connect -Catalog $catalog -Sha256 (Get-FileHash $catalog).Hash
```

```text
/play 可用游戏
/play 安装游戏 pong
/play 陪玩列表
/play 陪我玩Pong
/play 停止陪玩
/play 已安装游戏
/play 升级游戏 pong
/play 回退游戏 pong
/play 卸载游戏 pong
```

若从 HTTPS 获取目录，将 Connect 的两个参数改为目录 URL 和通过可信渠道取得的 SHA-256。新版本上线后需要重新 Connect，再执行升级。回退和卸载可离线操作。原生套件和提供方还需在陪玩菜单中审查并批准。详见 [P02 与 P03 开发及验收说明](packages/plugin-sdk/README.md)。

## 从源码构建

建议使用 Windows x64、Node.js 24.15+（24.x）、npm、PowerShell 7.4+。构建陪玩还需要 Rust stable MSVC（2024 edition）、Visual Studio C++ 构建工具和 Windows SDK。桌面联调需要 WebView2 和交互式桌面。单独构建形象包无需 Rust。

```powershell
npm ci --ignore-scripts
npm run list
npm test
npm run pack:plugins
```

`npm test` 检查版本、清单、资源绑定和默认 Rust 测试。需要专用环境的测试不会自动运行。`npm run pack:plugins` 构建全部插件，逐项校验 ZIP 内容，并在根目录 `dist/catalog.json` 写入包名、ID、版本、文件名、字节数及 SHA-256。产物与本机安装记录不纳入 Git。本地 catalog.json 适合开发验证。正式源使用单独的签名目录 signed.json。

### 单独构建

```powershell
npm run build:avatars
npm run build:play
npx lerna run build --scope=@servant/avatar-whale
npm run build --workspace=@servant/game-pong
npm run build --workspace=@servant/game-rubiks-cube
npx lerna run test --since=origin/main
```

单包构建更新所选 ZIP 及其清单。分发整套包之前运行 `npm run pack:plugins` 刷新索引。请用完整测试覆盖公共工具修改。游戏独立发布，索引只引用各包的当前版本。

## 使用与验收

- 形象 ZIP 解压到宿主程序旁的 `avatars/` 下，保留 `haiyue.<角色>/avatar.json` 层级。右键预览、安装或切换。
- 将可信的陪玩 ZIP 解压至持久目录，在解压目录执行 `./play/tools/register.ps1 Install`。从宿主右键菜单打开，或在聊天框输入 `/play 陪玩列表`。卸载使用同一脚本的 `Uninstall` 选项。注册依赖本地路径，程序移动或升级后请重新注册。原生扩展以当前用户权限运行。
- 若宿主与插件仓库是同级目录，打包后执行 `npm run check:host`。也可指定宿主路径。

```powershell
npm run check:host -- -HostExe D:/HaiyueStudio/Servant/dist/HaiyuePet.exe
npm run check:build
npm run check:integrity
npm run check:signatures
npm run check:online
npm run check:delivery
npm run check:games
```

联调脚本会核对索引、解压当前构建的四个包，复制宿主程序到临时目录，使用独立档案测试形象切换、PNG/HYA 动画、Pong 对局、停用、重新启用、异常摘要拦截和卸载。请只对自己构建或审核过的代码运行此命令。临时目录路径会在完成时打印。

## 独立版本

各工作区均为 private，Lerna 使用 independent 模式。修改单个版本时用以下命令同步 npm 元数据、锁文件和原生清单。命令只更新本地文件，不提交、不打标签、不上传。

```powershell
npm run version:plugin -- @servant/avatar-whale 1.0.1
npm run version:plugin -- @servant/game-companion 0.44.1
npm run version:plugin -- @servant/game-pong 1.1.1
```

形象包的工作区元数据保存在 `avatars/<name>/package.json`，`content/` 内仅允许宿主认可的文件。原图和制作工具见 [authoring](authoring)。陪玩构建将本机二进制校验值写入 `target/pins/`，不会覆盖跟踪的发行清单。默认构建不依赖其他项目源码。使用外部游戏开发工具时，将 [Games](https://github.com/HaiyueStudio/Games) 放在与本仓库同级的位置。
