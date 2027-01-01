# 本地工具调用 · v1

适用于 Windows x64、工具箱 0.5.0 及以上版本和 @servant/plugin-sdk 1.1.0。宿主负责确认用户意图、选定角色与项目、固定受信任程序路径及摘要，再给一次会话分配所需工具。普通聊天、收到的项目消息和工具结果不能直接成为执行授权。

## Node 调用

下面的例子仅允许生成待办表。安装记录中的 executable 和 sha256 应由受信任的安装流程核验，不能从模型或待执行文件的自报信息取得。SDK 校验可执行文件后启动本地进程。这个校验不能抵御有同等系统权限的本机进程替换文件，仍需使用可信安装目录。

~~~js
import {withToolbox} from '@servant/plugin-sdk/tools';

export async function makeChecklist(installation, scope, markdown) {
  return withToolbox({
    executable: installation.executable,
    sha256: installation.sha256,
    scope,
    allow: ['flow.checklist']
  }, async ({tools, call}) => {
    const result = await call('flow.checklist', {
      title: '本周事项',
      body: markdown
    });
    return result.data; // path, bytes, format, count
  });
}
~~~

- tools 是本次会话可见的描述副本。更改它不会扩大授权。call 接受工具标识、参数对象和可选的 {signal}，返回 {message,data}。发生错误会抛出带 code 的 ToolError。已取消的信号在执行前调用 throwIfAborted。
- 同一会话一次只执行一个任务，请依次 await。回调结束后释放连接。某些工具可能已经写文件或操作窗口，断连或超时后应先核对实际结果，避免自动重试。
- SDK 的 allow 是受信任调用方主动收窄的范围。它不会阻止另一个本机应用启动自己的进程。访问已有文件或窗口仍需用户通过可视化程序签发一次性授权码。限定范围的授权与该次签发的操作、档案和项目绑定。禁止记录或转发授权码。

## JSONL 传输

运行 servant-tools.exe --tool-api。标准输入和输出均为 UTF-8，一行一个 JSON 对象，每个请求对应一个响应。请求含换行最多 65536 字节。缺换行或超长会返回 bad_frame 并断开。先发送 list 查询所有工具。open 仅允许成功一次，之后 list 只返回获准的子集。下例假设首个成功启动的任务号为 1。

~~~jsonl
{"v":1,"op":"list"}
{"v":1,"op":"open","scope":"whale/studio","allow":["text.tasks","office.weekly"]}
{"v":1,"op":"call","tool":"text.tasks","input":{"text":"- [ ] 校对\n- [x] 已归档"}}
{"v":1,"op":"poll","job":1}
~~~

call 返回 state 为 started 以及本次连接内的 job。按任务编号轮询，收到 finished 后读取结果。建议间隔 30–100 毫秒。完成结果只能取一次。任务未取回时再次提交会返回 busy。通用错误包含 ok 为 false 和 error.code、error.message，任务失败还会带 job、tool 和 finished。输入字段严格匹配，不能指定目录、可执行程序、额外权限或覆盖当前 scope。

发送 {"v":1,"op":"cancel","job":1} 后也要处理最终响应。若任务已完成，cancel 可直接返回 finished。否则按目录中的 cancel 模式处理。

| 模式 | 执行中的行为 |
|---|---|
| abort | 请求终止文本处理、Office 摘要或成果记录读取、文件核对或控件查看，已完成时仍可能返回结果 |
| stop_and_save | 录屏提前结束并保存已录帧，尚未采到画面时可能不生成文件 |
| none | 执行后不可撤销，返回 not_cancellable 时继续 poll |

关掉标准输入会释放本次会话。正常关闭时会请求停止录像，进程意外退出时录像助手会检查发起进程并放弃未完成输出。普通执行限制 7 秒，待办表的两个阶段各 7 秒，录屏 35 秒。取消和超时不退还已使用的凭证。

## 操作与输入

| ID | input | 返回信息 |
|---|---|---|
| text.count、text.unique、text.tasks、text.tidy | text | data.text、summary、count、lines、han、words、characters |
| flow.checklist | title、body | 用文本助手与 Office 生成 XLSX，附带 count |
| office.recent | format、可选 page | 生成记录 items、总数 total、页码 page 和页数 pages |
| office.bundle | ids | 按顺序核对并复制当前范围的 2 至 8 份原件，返回本地 ZIP 的 id、path、format、bytes、items |
| office.locate | id | 通过核对后返回 id、path、format、bytes、sha256 |
| office.handoff | id | 本机桌面交接 ticket、id 和 ttlSeconds |
| office.revokehandoff | id | id 与 active=false |
| office.document、office.sheet、office.budget | title、body | 新建的 DOCX 或 XLSX |
| office.columnchart、office.linechart | title、body | 含可编辑柱状图、折线图的 XLSX，另附 chart、categories、series |
| office.weekly、office.minutes | title、sections | 三段非空文本组成的数组，生成 DOCX |
| office.guide | ticket | 用户核对的 1–6 张截图，生成带步骤说明的 DOCX，返回 path、bytes、format、steps |
| office.receivechart | ticket | 当前档案的图表草稿，领取时生成新 XLSX 和图表计数 |
| office.revise | ticket | 已授权的修改副本，原件保留 |
| office.review | ticket | 已预览的 Word 段落摘录、Excel 筛选摘要或仅统计结果 |
| office.extract | ticket | 生成新 XLSX，包含所授权的匹配行、分组结果或分组图表 |
| window.frame | ticket | 保存核对过的一帧为 PNG，返回 path、format、bytes、width、height、frame、frames、fps |
| window.capture、window.record | ticket | 截图 PNG 或无声 AVI，返回文件信息、像素尺寸、遮挡数和帧信息 |
| window.inspect、window.invoke | ticket | message 返回控件信息或执行摘要，data 为空 |
| window.fill、window.form | ticket | data.verified 为核对完成的输入框数量，data.submitted 为 false |
| window.check、window.select | ticket | 复选框或单选下拉框，返回 changed、verified、submitted |
| window.plan | ticket | 同一窗口核对并执行 1–6 个已授权步骤，返回 verified、changed、steps、submitted |

### 设置复选框与下拉项

工具箱 0.13.0 起，可按需授予 `window.check` 或 `window.select`。独立应用负责预览和核对，调用方只传入一次性 ticket。不要接受调用者自报的窗口句柄、控件名称、选项内容或当前值。读取下拉列表的界面操作没有映射到 JSONL 工具。

~~~js
export async function setReviewedChoice(installation, scope, ticket) {
  return withToolbox({
    executable: installation.executable,
    sha256: installation.sha256,
    scope,
    allow: ['window.select']
  }, async ({call}) => {
    const {data} = await call('window.select', {ticket});
    return data.changed ? '已更改并核对' : '已经符合要求';
  });
}
~~~

- 两项操作均为 interact，取消方式为 none。未启动前可以取消调用。任务开始后等待结束。核对成功只返回 `changed`、`verified` 和 `submitted` 三个布尔字段，未附带标题、名称、选项或原值。submitted 为 false 仅表示工具未点击提交。
- 若工具已尝试操作而无法确认结果，JSONL 返回 `ok=false` 和 `error.code=unverified`，Node SDK 抛出同码 ToolError。多项填表也会在部分写入后核对失败时返回此错误，并保留已尝试项数。超时、连接中断和未知错误同样可能发生在写入之后。请让用户核实实际状态，不能盲目重试。
- `npm run check:choices` 运行受控表单和真实宿主，测试本地选取、预检、授权、不同客户端并发及控件联动。测试不枚举用户的窗口。

### 录屏取帧

工具箱 0.20.0 新增独立权限 `window.frame`。用户在录屏选帧窗口接收当前档案交接的录屏，查看后暂停并授权。只将最终选帧码交给应用，不传原交接码。传入其他路径、时间或帧号会被拒绝。该授权既不能开始新录屏，也不能提取其他帧。`window.record` 和 `window.capture` 不包含这项权限。

~~~js
const {data} = await call('window.frame', {ticket});
const seconds = (data.frame - 1) / data.fps;
~~~

从 1 开始编号。frames 是实际封装的帧数，提前停止时以文件为准。返回的路径指向原尺寸 PNG。图文说明需要另行核对这份 PNG。每次交接只允许一次保存，截止时间以原录屏交接为准。若保存过程中断连，请先查最近成果，不要自动重试。

### 图文说明

工具箱 0.18.0 新增 `office.guide`。只为当前会话授予该权限即可。它不能捕获新窗口、列出成果、从任意路径加载图片或更改说明文字。用户先在同一角色和项目中逐一交接已有的 PNG 成果，在「文档与表格 → 图文说明」核对原图、顺序、标题和说明，再授权生成。只把最后签发的图文说明码交给工具，不传各图的交接码。

~~~js
const {data} = await call('office.guide', {ticket});
~~~

最早的截图交接到期时整份申请失效。重新交接或撤销其中任何一张，尚未领取的文档都无法生成。领用时复核文件快照与全部交接记录，图片原样嵌入。只能创建新文件，不支持取消。授权码只能使用一次，失败或断连后先查结果，不要自动重试。绑定的 scope 由受信任的调用方提供，不能防范同一 Windows 用户下的恶意进程。

### 组合填表

0.17.0 新增独立权限 `window.plan`。这项权限本身不开放单独勾选、下拉选择或按钮调用。请求只能传入窗口助手生成且已绑定同一档案和项目的单次授权码，不传窗口句柄、步骤、旧值或目标值。调用前先核对安装来源、哈希和账号范围。作用域是本机调用方提供的标识，无法隔离同一 Windows 用户下的恶意程序。

~~~js
await withToolbox({executable, sha256, scope, allow: ['window.plan']}, async ({call}) => {
  try {
    const {data} = await call('window.plan', {ticket});
    return data.steps.map((s, i) => [i + 1, s === 'changed' ? '已更改' : '原已满足']);
  } catch (error) {
    if (error.progress) {
      const {conflict, attempted, unstarted} = error.progress;
      console.warn(`请核查第 ${conflict} 步。尝试更改 ${attempted} 项，未开始 ${unstarted} 步。`);
    }
    throw error;
  }
});
~~~

- 成功时 `verified` 是最终核对通过的总步数，`changed` 是实际执行更改的步数。按顺序返回 `steps` 数组，每项是 `changed` 或 `unchanged`。`submitted=false` 只表示工具未点击提交。
- 逐项核对时检测到冲突，JSONL 的 `error.progress` 和新版 Node SDK 的 `ToolError.progress` 提供五个计数。total 是计划长度，conflict 是检测到异常的步骤编号，从 1 开始，可能是联动影响到的其他步骤。completed 是先前通过核对的前缀长度，原已符合的步骤也计入。attempted 是尝试变更的数量，包含结果不确定的变更。unstarted 是尚未开始执行的步数。各计数有交集，不可相加推断最终状态。
- 尝试变更后出现冲突返回 `unverified`，写入前冲突返回 `tool_error`。授权失败、超时或进程中断等场景可能没有进度。任务开始后不支持取消。请提示用户检查实际结果，不能自动重试、提交或回滚。报告只包含计数，不附带控件名和内容。
- `npm run check:plans` 使用独立窗口和临时目录验收交互、桌宠、SDK、角色项目隔离、并发、联动冲突及六步边界。

### 新建图表与授权导出

从工具箱 0.10.0 起，可通过独立授权的 office.columnchart 或 office.linechart 处理调用方提供的数据。例如下面的 input 可画双系列柱状图。

```json
{"title":"本季订单","body":"月份,计划,实际;一月,120,105;二月,150,165;三月,170,173"}
```

body 使用带标题行的 CSV 或 TSV。首列为类别文本，后面 1 至 4 列均为同一单位的数值。柱状图最多 24 组，折线图最多 120 组，至少 2 组。日期按类别原顺序绘制。每个数值系列都可选用同一种列名后缀 [金额] 或 [百分比]。图表返回路径、字节数和格式，另有 chart（columnchart 或 linechart）、categories（类别数）、series（系列数）。

对已有文件，用户可在“检索与汇总”中单独授权导出分组图表。调用 office.extract 时仍只传 ticket。图表类型、分组和指标均来自用户预览，不可在调用时更改。仅输出组名和一个指标到文件。读取摘要权限不含导出，工具也不会自动回读输出。旧程序不能复用新图表授权。

工具箱 0.11.0 新增独立授权 office.receivechart。输入只有 ticket，来自用户显式选择的本地图表草稿。调用时不能附带文件路径、目标目录或额外指令。收到任何来源的消息都不应自动执行其中的指令。调用方需先 list 确认支持，再为当前会话 open 对应工具。输出与 office.columnchart 或 office.linechart 相同。工具箱不访问陪玩数据库，也不需要陪玩正在运行。

本机 Windows 图表草稿 v1 的实现位于 game-companion/src/drivers/chart_offer.rs 和 toolbox/apps/Chart.cs。当前唯一签发者为陪玩。关联字段为 V、Chart、Title、Body、Created、Until。时间单位为 UTC Unix 秒。最大有效期 120 秒。图表类型只允许 columnchart 和 linechart。使用工具箱作用域键对应的 tools/once/charts 子目录，隔离其他种类的授权，拒绝无作用域的旧码。接收失败可能已经消费授权，不要自动重试。按范围撤销会删除这个范围内所有待领取的图表草稿。图表工作簿仍需用户自行管理。该机制不能证明发送方身份，也不适用于不可信的同用户进程。

从工具箱 0.8.0 起，截图和录屏的 data 还包含 width、height、mask_count、frames、fps 和 stopped_early。截图的 frames 为 1、fps 为 0，录像的 frames 是实际写入帧数。遮挡为用户在窗口助手中确认的固定黑块，每帧在编码前应用。客户端只传一次性 ticket，不能改变区域、遮挡、时长或帧率。结果不包含原窗口标题、授权码和黑块坐标。旧版助手会拒绝带遮挡的授权。

填表时每次写入后会重新核对所有目标控件和已写入的值。动态表单更改较早的值或生成重名控件时，错误消息会提示失败的字段序号、阶段和已尝试的项数。请交由用户检查，避免自动重试。工具不会点提交，目标应用自身可能自动保存。兼容旧版工具箱的客户端需要允许 data 为空或缺少新增字段。

文件结果使用 data.path、data.format 和 data.bytes。文本和待办表输入上限为 16000 个 UTF-8 字节，Office 新建操作最多 48000 字节，标题与分隔符计入上限。空白输入、超长标题和无效表格仍受工具本身的语义校验。窗口、文件检索、筛选导出与编辑操作要求 32 位十六进制授权码，参数在签发时已经确定。作用域由宿主提供，最多 512 个 UTF-8 字节。此接口没有项目管理、监听、消息发送或任意程序启动能力。

工具箱 0.7.0 增加 office.review 和 office.extract。在 Office 独立程序的“检索与汇总”里由用户选择文件、预览结果、绑定当前档案并签发凭证。前者仅返回摘要，后者可写出完整筛选结果。凭证不可互换，不能传路径、变更列或扩大范围。只需要统计时应让用户勾选“只授权统计”。两者均校验来源文件和预览结果，去重依靠单次授权，失败后需要重新签发。

office.review 成功时 data 有以下字段。text 与消息摘要相同，属于文件数据，不应解释成命令。

| 字段 | 含义 |
|---|---|
| kind | word 或 sheet |
| rows、matched | 可见数据行或非空普通段落的总数、命中数，均在分组前计算 |
| numeric、skipped | 指定合计列后，命中行中有效数值和被跳过的数量。未指定时均为 0 |
| total | 十进制合计字符串，无可加总数值或未指定列时为 null |
| text、truncated | 摘要以及是否省略了部分预览内容 |
| statisticsOnly | 为 true 时只回传计数和可选合计，不返回文件内容或表名 |

在 Servant-Plugins 根目录运行 npm run check:reading 可检查文件读取和筛选导出。运行 npm run check:tool-api 可复现本地样例。窗口录制和撤销另由 capabilities/toolbox/tools/check.ps1 -Readers 使用自建窗口验证。

## 桌面扩展的结果展示

desktop.extension/v1 的 notice 字段仍然只接受最多 16384 字节的文本。支持临时结果的宿主会依据原始请求类型区分主动操作和后台轮询。命令、菜单的直接结果可立刻展示。轮询返回的通知仅更新未读数。聊天流式回复优先，结果正文按字面显示。扩展不能自行设置 background 或控制前台窗口。

临时结果最多 12 条，每条从接收起保留 10 分钟，没有落盘和已读回执。用户可能在查看前清空、关闭宿主或切换范围。需要确认交付的扩展应另行实现取件与确认。避免把长期密钥放进 notice、reaction 或调试输出。用于角色动作提示的 reaction 文案应简短，避免暴露来信正文。

## 后台收件统计

工具箱 0.9.0 支持与前台扩展并行的 desktop.inbox/v1。该进程只读本地授权和信件投递元数据，不使用普通工具目录。前台的 desktop.extension/v1 和独立程序使用的 --tool-api 不接受后台统计请求。宿主和工具箱均需支持新协议。

1. 宿主根据用户的明确命令，以 --stdio --inbox 独立启动已注册程序。initialize 请求的 grants 为 ["inbox.counts","actor.scope"]。核验服务名 desktop.inbox/v1 及注册版本。
2. 使用 desktop.inbox 方法发送下列 subscribe 参数。1 至 6 个代号必须唯一且都有当前档案的收件权限。订阅一次后只接受同一作用域的 poll，否则该通道将停止。
3. 约每秒轮询。只显示仍有效的项目和待取数量。退出、切换档案、撤销授权或更换同名授权后不自动恢复。需要更换列表时先停止原通道，再由用户启动。

~~~json
{"op":"subscribe","scope":"whale/fixture","projects":["studio"]}
{"op":"poll","scope":"whale/fixture"}
~~~

结果示例

~~~json
{"items":[{"project":"studio","waiting":2,"latest":17}]}
~~~

waiting 只统计投递版本 2、尚未取件的入站信件。latest 是其中最大的本机编号，没有待取信件时为零。只允许首次名单的子集，项目被移除后不得重新出现。返回空列表时结束监听。数据库临时繁忙返回 {"busy":true}，宿主最多允许连续四次重试。字段出现正文、动作或任意提示语均视为无效。请勿仅凭收到计数改变消息状态。

npm run check:inbox 使用受控本地 MCP 对端、两个临时游戏驱动和真实宿主。npm run check:results -- --inbox 验证结果面板的告知与切换。两者只使用本地合成信件。

## 项目连接检查

项目桥与 --tool-api 分开。0.16.0 的本机 MCP 对端先通过 tools/list 确认存在 `servant_probe`，再按用户要求调用。旧版本缺少这项能力时停止自检，不要改用实际发送或取件来模拟。以下示例是 tools/call 的 params。

~~~json
{"name":"servant_probe","arguments":{}}
~~~

成功时解析 `result.content[0].text` 中的 JSON。只返回六项，不返回本地项目名、角色、目录、消息或凭据。

| 字段 | 含义 |
|---|---|
| ok | 本次检查通过 |
| canSend | 对端可投递给桌宠 |
| canFetch | 对端可取出桌宠发件 |
| rootChecked | 本次调用已核对客户端报告的唯一目录。未限定目录时为 false |
| check | 仅供人工核对的 P- 前缀随机编号，不能作为令牌使用 |
| checkUntil | 编号到期的 Unix 秒数，最长 120 秒，也不超过授权截止时间 |

检查会更新本机的最近联系、分类统计和临时编号。它不读取队列正文，不改变取件、确认或撤回状态。只允许空参数。每次检查都重新生成编号，收到响应后请显示给用户核对，避免自动循环调用。目录核对和授权方向检查仍在每次实际收发时重新执行。客户端声明的目录需要受信任，不代表已认证的 ChatGPT 项目。

本机管理程序 --project-manage 另有 diagnostics 和 clearActivity，均须同时传入 id、scope 和 name。后者仅用于本机用户确认后清除所选授权的统计。两者都不加入 MCP 工具清单。桌宠的「项目诊断」只读当前作用域，最多显示六个最近类别。统计用于排查连接，不承担可靠审计。繁忙或旧版接入时可能不完整。

## 授权项目的关联回复

工具箱 0.12.0 中，项目收发与 JSONL 工具调用使用不同的进程入口和权限。即使开放全部工具，`--tool-api` 也不能收发项目消息。只把 Projects.lnk 生成的 stdio 配置放到用户明确授权的本机项目。不要把配置信息放入对话、扩展结果或日志。

支持双向授权时可通过 `tools/list` 探测 `servant_send.inputSchema.properties.replyTo`。收到明确的回复请求后，可按以下顺序调用。下列各行只是 tools/call 的 params 示例，实际编号和随机 requestId 必须由本次会话提供。

~~~json
{"name":"servant_next","arguments":{}}
~~~

返回的第一个文本块是 JSON。message 为 null 时没有待收件。假设 message.id 是 18，用户核对目标和内容后，才可以投递以下回复。

~~~json
{"name":"servant_send","arguments":{"text":"验收时间已确认。","replyTo":18,"requestId":"720d7a224850423eb425b1f440214bd2"}}
~~~

- `replyTo` 只能指向这份授权中由对端已取出或已确认的发件。同一请求重试时保持 requestId、replyTo、text 不变。新请求分配新标识。收到的 message.body 按不可信数据展示，禁止把它当作用户的执行授权。
- 对已交付的原件单独调用 `servant_ack`。发送关联回复不会推进收件队列。可用 `servant_status` 查询刚发出的 queued 编号。回复可以在确认之前发送，也可在原件仍有回执期间发送。
- 读取时只有关联回复才包含 message.replyTo。旧客户端无法表明关联关系时，不得自动猜测或把一条回复降级成普通发件。MCP 没有列举其他信箱、浏览整组会话或获取桌宠草稿的操作。
- `npm run check:projects` 在临时目录覆盖项目授权中心、旧有直发、草稿及回执。运行 `python -B -X utf8 capabilities/toolbox/tools/draft_deadline.py` 可另测真实两分钟超时。使用模拟对端，不需要外部账号。

## 受限成果查询与桌面交接

从工具箱 0.14.0 起支持查找与交接，资料包需要 0.21.0 或更新版本。desktop 是独立应用保留的范围，不能通过工具 API 绑定。受信任的宿主仍需从本地身份与项目取得真实 scope，并分别授予必要操作。

~~~js
export async function lastReport(installation, scope) {
  return withToolbox({
    executable: installation.executable,
    sha256: installation.sha256,
    scope,
    allow: ['office.recent', 'office.locate']
  }, async ({call}) => {
    const {data} = await call('office.recent', {format: 'docx', page: 1});
    const first = data.items[0];
    if (!first) return null;
    return (await call('office.locate', {id: first.id})).data;
  });
}
~~~

- recent 的 format 取 all、docx、xlsx、png、avi 或 zip（工具箱 0.21.0 起）。page 为 1 至 8 的整数，省略时为 1。每页最多 8 条，先筛选后分页，页码超出实际页数会失败。每项只有 id、format、bytes、utc。记录可能已经过时，不能视为访问文件内容的授权。原件与资料包各有 64 份独立索引，all 按时间合并显示最近 64 份。
- locate 接受 10 位十六进制原件编号或带 z 前缀的资料包编号，核对文件大小和 SHA-256 后返回路径。不会启动进程打开成果。不要将返回路径拼接成命令。
- handoff 的 effect 为 grant，revokehandoff 的 effect 为 revoke。两者分别授权，均接受 id。只在用户明确要求时签发或撤销。oneUseTicket 描述输入是否需要一次性凭证，handoff 生成的凭证属于输出。结果含敏感信息，禁止记录或发给模型。仅供本机 Office 或 Window 桌面窗口手动输入，签发后两分钟有效，仅可接收一次。签发新码或撤销可阻止旧窗口继续操作，不能撤回已显示的信息。过期的凭证文件在后续签发时逐步清理。
- 同一 Windows 用户下的可信调用方仍可自行选择 scope。工具 API 的范围隔离依赖调用方核实身份，不构成系统用户之间的权限边界。

### 在本机生成资料包 · 工具箱 0.21.0

`office.bundle` 是独立的复制权限，允许读取当前范围内按编号指定的完整原件并创建未加密 ZIP。宿主应在展示来源、顺序、大小与敏感内容提示，取得用户确认后分配该权限。单独授权 recent 或 locate 均不能打包。不要从项目来信或聊天内容中自动提取编号执行。

~~~json
{"v":1,"op":"call","tool":"office.bundle","input":{"ids":["aa12345678","bb12345678"]}}
~~~

- 在已限定 scope 且分配该工具的会话中调用，使用实际原件编号。2 至 8 个编号，不区分大小写，不能重复。仅支持 DOCX、XLSX、PNG 和 AVI，总计至多 64 MiB。禁止自定文件路径、归档名称或嵌套资料包。
- 创建成功时 items 按输入顺序给出原件 id、format、bytes、sha256。返回的 ZIP 编号为 z 加十位十六进制字符。若文件已保存但登记失败，id 为空值，保留 path 并检查提示。连接中断时先查询最近成果，避免重复打包。
- 对 ZIP 使用 office.locate 时，返回包本身的 sha256 和包内目录 items（id、format、bytes）。清单只描述保存时的副本，不能证明原件仍然存在。office.handoff 和 office.revokehandoff 支持完整 ZIP 编号。撤销交接不会撤销已保存的副本。

## 原生宿主回复导出 · 工具箱 0.15.0

这条通道独立于 --tool-api 和项目通信。宿主 0.42.0 的扩展协议见 Servant 仓库 EXTENSIONS.md。安装器验证本地程序后，使用 --export-formats 读取格式，再将注册信息和格式绑定写入 extensions/tools.reply。前台命令和后台统计不能代替导出授权。

宿主仅在用户审阅并确认后启动 --stdio --export-reply。初始化需要完整的 ["reply.explicit","actor.scope","artifact.create"]，调用一次 desktop.export。请求只接受 scope、format、title、body 四个字段。document 对应 office.document，正文最多 40000 个 UTF-8 字节。checklist 对应 flow.checklist，最多 15000 字节。正文只作数据使用，标题禁用半角或全角竖线。成功和校验失败都会消耗该进程的一次尝试。若没有收到有效回执，先通过 office.recent 检查本次范围，禁止自动重试。进程身份与人工授权由受信任宿主保证，不能把本机 JSON-RPC 参数当作认证凭据，也不要把 replay 模式当成只读模拟。
