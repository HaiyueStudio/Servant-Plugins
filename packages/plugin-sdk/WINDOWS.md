# Windows 第三方接入

以下命令从 Servant-Plugins 根目录执行，使用 PowerShell 7.4+、Node.js 24 和 Windows x64。工作来源与桌面应用的安装和授权相互独立。

## 原生桌面扩展

以独立的 `notes` 工程为例。程序需实现 `desktop.extension/v1` 的 JSON-RPC 初始化和关闭握手，ID 和版本与清单一致。可运行的 C# 样例见 [桌面扩展测试](../../tools/desktop-package.test.mjs)。在 `notes/package.json` 写入以下描述。

```json
{
  "private": true, "name": "@servant/notes", "version": "1.2.3",
  "servant": {
    "api": 1, "kind": "capability", "runtime": "native", "id": "notes",
    "entry": "dist/servant-notes.exe",
    "files": ["dist/servant-notes.exe", "dist/help.txt"]
  }
}
```

先构建入口并准备帮助文件。省略 files 时仅包含入口。文件限定在 dist 下，拒绝路径穿越、链接、大小写冲突和官方保留入口。保留 play 和 tools 给官方包。打包时生成摘要并回读 ZIP。摘要不能证明发行者身份，只注册已核实来源的程序。桌面扩展以当前用户权限运行。

```powershell
$tools = (Resolve-Path tools).Path
Push-Location ./notes
try {
  node "$tools/validate.mjs" .
  if ($LASTEXITCODE) { throw '校验失败' }
  & "$tools/pack.ps1"
} finally { Pop-Location }
$target = Join-Path $env:LOCALAPPDATA 'ServantExamples/notes-1.2.3'
Expand-Archive -LiteralPath dist/notes-1.2.3.zip -DestinationPath $target
node tools/desktop-register.mjs register "$target/notes" "笔记"
if ($LASTEXITCODE) { throw '注册失败' }
& ../Servant/dist/HaiyuePet.exe --extension-test notes
```

使用全新解压目录。注册会复核清单和文件，不覆盖已有同名注册。退出扩展后运行 `node tools/desktop-register.mjs unregister "$target/notes"` 注销，确认后可自行移除解压目录。注销命令仅删除匹配的当前用户注册，不会删除其他文件。

## 公司采集器只读接入

安装 Windows x64 MSVC Rust 工具链。每个来源选择独立 ID。以下示例创建新的目录，内含 plugin.json 和 servant-feed.exe。不要把 Python 开发包、凭据或工作库放进该目录。

```powershell
New-Item -ItemType Directory -Force dist | Out-Null
node packages/plugin-sdk/collector.mjs build external.review 1.0.0 dist/collector-review-1
node packages/plugin-sdk/feed.mjs dist/collector-review-1
```

1. 在运行中的宿主安装该工作来源目录。安装不自动授权。选择「授权只读采集器或更换配对码」，输入账号及范围代号（各 1 到 64 个 ASCII 字母、数字、点、下划线或短横线）。复制仅显示一次的配对码后保存。把配对码保存在可信采集器的凭据存储中，避免出现在源码、参数和日志中。宿主只保存摘要。
2. 采集器自行验证平台身份和实际访问范围，先去除正文中的敏感信息。以下示例中的 secret 由调用方读取。正式卡片须使用稳定无路径的键，证据由 SDK 将原始引用映射为带 ref- 前缀的 SHA-256 值。不要在标题或下一步中嵌入凭据或私有链接。
3. 保持宿主运行，由同一 Windows 用户调用。SDK 通过标准输入提交，独立 AppContainer 中继仅获得卡片批次和游标，返回内容必须与输入一致。此入口不提供工作库读取或平台写入能力。

```js
import {submitPage} from './packages/plugin-sdk/collector.mjs';

export function sendBaseline(hostAbsolutePath, secret) {
  submitPage(hostAbsolutePath, {
    id: 'external.review', account: 'account-a', area: 'team-1', secret,
    sequence: 1,
    items: [{key: 'demo-1', revision: 1, state: 'waiting',
             title: '示例任务', next: '等待复核', evidence: ['msg/demo-1']}]
  });
}
```

每个授权范围的第 1 批是完整静默基线，以后仅发送增量，批次序号严格加一。来源修订号与批次序号独立。卡片变更须提高原始修订号，SDK 按 `2 × 原始修订号 + 1` 映射到新格式。始终传原始值，避免重复映射。迁移前确保映射后高于原有修订。每批最多 256 条，完整请求最多 256 KiB。此入口不支持分页快照，超限时缩小授权范围，不能截断基线。

成功后才保存新的批次序号。重复、跳号、错误范围和已撤销的配对均拒绝。提交结果不明时先核对，不自动重发或跳过。必要时重新配对并从完整基线开始。重新配对保留已有卡片，旧配对码失效。撤销会删除对应范围，卸载会移除来源。更换此类包目前需重新安装并配对。平台 OAuth、实际企业接口和用户授权策略由公司侧采集器实现。
