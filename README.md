# Servant Plugins

[Servant 桌宠内核](https://github.com/HaiyueStudio/Servant) 的官方插件工作区。npm Workspaces 管理依赖，Lerna 10.1.3 按包调度。Rust 能力扩展使用 Cargo 构建，形象包由 HYA、PNG 和清单组成。使用插件时无需安装 Node.js 或 Lerna。

| 工作区 | 插件 ID | 内容 |
| --- | --- | --- |
| [@servant/game-companion](capabilities/game-companion) | play | Windows 陪玩扩展、游戏运行时、策略研究和学习 |
| [@servant/avatar-whale](avatars/whale) | haiyue.whale | 小鲸 |
| [@servant/avatar-maple](avatars/maple) | haiyue.maple | 小枫 |
| [@servant/avatar-swordsman](avatars/swordsman) | haiyue.swordsman | 凛 |

## 从源码构建

建议使用 Windows x64、Node.js 24.15+（24.x）、npm、PowerShell 7.4+。构建陪玩还需要 Rust stable MSVC（2024 edition）、Visual Studio C++ 构建工具和 Windows SDK。桌面联调需要 WebView2 和交互式桌面。单独构建形象包无需 Rust。

```powershell
npm ci --ignore-scripts
npm run list
npm test
npm run pack:plugins
```

`npm test` 检查版本、清单、资源绑定和默认 Rust 测试。需要专用环境的测试不会自动运行。`npm run pack:plugins` 构建全部插件，逐项校验 ZIP 内容，并在根目录 `dist/catalog.json` 写入包名、ID、版本、文件名、字节数及 SHA-256。产物与本机安装记录不纳入 Git。索引是本地构建结果，未提供在线签名和更新服务。

### 单独构建

```powershell
npm run build:avatars
npm run build:play
npx lerna run build --scope=@servant/avatar-whale
npx lerna run test --since=origin/main
```

单包构建只更新所选 ZIP。分发整套包之前运行 `npm run pack:plugins` 刷新索引。请用完整测试覆盖公共工具修改。当前游戏适配器随陪玩包分发，按游戏拆包尚未实施。

## 使用与验收

- 形象 ZIP 解压到宿主程序旁的 `avatars/` 下，保留 `haiyue.<角色>/avatar.json` 层级。右键预览、安装或切换。
- 将可信的陪玩 ZIP 解压至持久目录，在解压目录执行 `./play/tools/register.ps1 Install`。从宿主右键菜单打开，或在聊天框输入 `/play 陪玩列表`。卸载使用同一脚本的 `Uninstall` 选项。注册依赖本地路径，程序移动或升级后请重新注册。原生扩展以当前用户权限运行。
- 若宿主与插件仓库是同级目录，打包后执行 `npm run check:host`。也可指定宿主路径。

```powershell
npm run check:host -- -HostExe D:/HaiyueStudio/Servant/dist/HaiyuePet.exe
```

联调脚本会核对索引、解压当前构建的四个包，复制宿主程序到临时目录，使用独立档案测试形象切换、PNG/HYA 动画、Pong 对局、停用、重新启用、异常摘要拦截和卸载。请只对自己构建或审核过的代码运行此命令。临时目录路径会在完成时打印。

## 独立版本

各工作区均为 private，Lerna 使用 independent 模式。修改单个版本时用以下命令同步 npm 元数据、锁文件和原生清单。命令只更新本地文件，不提交、不打标签、不上传。

```powershell
npm run version:plugin -- @servant/avatar-whale 1.0.1
npm run version:plugin -- @servant/game-companion 0.41.1
```

形象包的工作区元数据保存在 `avatars/<name>/package.json`，`content/` 内仅允许宿主认可的文件。原图和制作工具见 [authoring](authoring)。陪玩构建将本机二进制校验值写入 `target/pins/`，不会覆盖跟踪的发行清单。默认构建不依赖其他项目源码。使用外部游戏开发工具时，将 [Games](https://github.com/HaiyueStudio/Games) 放在与本仓库同级的位置。
