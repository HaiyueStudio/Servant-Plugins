# Servant Play

独立 Windows 陪玩扩展。Rust 工程可以在没有宿主源码、形象包或外部 Games 目录的情况下构建。运行环境需要 Windows x64、MSVC Rust stable、Windows SDK、PowerShell 7.4+ 和 WebView2。

## 插件中心

0.43 支持 `/play 插件中心`、签名目录、手动回退和按需启用的后台自动更新。参见 [P04](../../P04.md)。新式原生驱动按运行时清单发现，在独立 AppContainer 内运行。

## 构建和安装

以下命令在本工作区目录执行。通过仓库根目录构建 ZIP 时使用 `npm run build:play`。外部 Games 研发脚本预期该仓库与 Servant-Plugins 同级。运行时也可用 `HAIYUE_GAMES_ROOT` 指定 Games 仓库根目录，源码指纹不一致会停止该候选的生成。

```powershell
./tools/build.ps1 -Check
./tools/register.ps1 Install
```

安装器将当前 `dist/servant-play.exe` 的路径、版本和摘要写入当前用户的 `%LOCALAPPDATA%\HaiyuePet\extensions\play.json`，程序和资源留在 dist。请仅安装自己审核过的原生构建。扩展享有当前用户权限。更新前从宿主菜单停止扩展，重新构建后再次执行 Install。注册操作不需要编译或替换宿主。

0.42 起首次启动没有直接可玩的游戏。在仓库根目录执行 `npm run pack:plugins`，然后按 [安装游戏](../../README.md#安装游戏) 固定目录摘要。若直接注册本工作区的 dist 构建，请使用本目录的 `tools/adapters.ps1 Connect` 连接同一批包。

在 Servant 右键「能力插件 → 游戏陪玩」，或在聊天输入框输入下列命令。

```
/play 可用游戏
/play 安装游戏 pong
/play 陪玩列表
/play 陪我玩Pong
/play 暂停陪玩
/play 继续游戏
/play 停止陪玩
/play 陪玩研究中心
/play 开启陪玩学习
/play 忘记陪玩习惯
```

`./tools/register.ps1` 支持 Status、Disable、Enable 和 Uninstall。卸载撤销注册，保留本地构建与档案。关闭运行中的扩展后再操作可立即退出游戏。注册文件变更也会在宿主轮询时被检测。

## 目录和数据

- `src/main.rs` 实现 desktop.extension/v1，处理菜单、明确指令、会话轮询、角色反应和训练调度。普通聊天不会由宿主路由至此。
- `src/partner.rs` 和 `assets/arcade` 提供独立的 game.session/v1 服务。使用前检查清单和构建时记录的二进制摘要。
- `src/depot.rs`、`brain/`、`game-sdk/` 和 `tools/` 存放运行时管理、策略、训练及研发工具。本地构建会暂存原生套件与示例服务用于核验和研发。play 发行 ZIP 只包含共用服务和管理工具。16 个街机的游戏实现和素材位于 ../../games 下，11 个原生套件和轨道接力也独立分发。
- 研究库沿用 `%LOCALAPPDATA%\HaiyuePet\game-depot`。新的游戏偏好与战斗同步统计保存在 `%LOCALAPPDATA%\HaiyuePet\play\profiles.sqlite3`，按角色与项目作用域隔离。扩展不打开宿主 memory.sqlite3，旧版库里的偏好不自动迁移或清除。
- `docs/` 为拆分前研发记录，`legacy/` 为旧宿主联调样例，不参与编译。历史脚本可能要求原工作区和外部开发工具。当前入口以本说明为准。

## 独立验收

```powershell
$catalog=(Resolve-Path ../../dist/catalog.json).Path
./tools/check-extension.ps1 -HostExe ../../../Servant/dist/HaiyuePet.exe -Catalog $catalog -Sha256 (Get-FileHash $catalog).Hash
```

脚本在临时用户目录注册扩展，用真实宿主拉取目录、启动 Pong 并检查连续 12 次手柄动作状态，随后测试停用、启用、异常摘要拦截和卸载。测试不使用日常用户档案。需要交互式 Windows 桌面。
