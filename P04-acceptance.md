# P04 实机验收记录

Windows x64 · 独立 HaiyuePet.exe 副本 · 临时 LOCALAPPDATA 与 WebView2 档案

- [P03 基线](https://github.com/HaiyueStudio/Servant-Plugins/releases/tag/plugins-v0.42.0) 和 [P04 正式发行](https://github.com/HaiyueStudio/Servant-Plugins/releases/tag/plugins-v0.43.0) 来自同一个私有仓库。P04 的签名目录序号为 2，发行提交为 689f154。目录到期时间为 2027-05-01T14:27:06.233779+00:00，需在此前续发。
- 当前目录包含 33 个 ZIP，每个 ZIP 和包内各文件已按 SHA-256 逐一复核。包括 29 个游戏包、3 个角色形象和陪玩扩展。签名覆盖目录和被目录绑定的归档。没有发布签名私钥。
- 安装、升级和回退通过真实下载验收。17 款游戏在本机全量检查。旧式套件检查注册和模板发现，原生提供方检查审批入口。没有替用户批准第三方原生候选。
- 新增潮汐救援只需独立构建游戏 Cargo 工作区。在线验收在同一个已安装的陪玩进程文件上完成游戏安装、训练和对局，校验前后主程序摘要不变。
- 游戏窗口需要前台焦点。并行跑两组宿主测试曾出现一次 Pong 已启动但没有收到足够的连续手柄帧。单独运行同一份回环下载测试通过。执行验收时请逐项运行。

## 在线分发与更新


```text
已验证签名 plugins-v0.42.0
已注册 play 0.42.0，请从宿主重新打开陪玩
PASS center Install pong 1.0.0 OK
PASS play active=true animation=Some("controller") frames=12 Some("Pong已启动。W / S 操作左侧球拍，R 重开")
已验证签名 plugins-v0.43.0
已注册 play 0.43.0，请从宿主重新打开陪玩
已恢复 play 0.42.0
PASS play active=true animation=Some("controller") frames=12 Some("Pong已启动。W / S 操作左侧球拍，R 重开")
已恢复 play 0.43.0
PASS play active=false animation=None frames=0 Some("EnableAuto OK")
已验证签名 plugins-v0.43.0
Upgrade pong 1.1.0 OK
自动更新检查完成
PASS scheduled upgrade to 1.1.0
PASS play active=true animation=Some("controller") frames=12 Some("Pong已启动。W / S 操作左侧球拍，R 重开")
PASS play active=false animation=None frames=0 Some("Rollback pong 1.0.0 OK")
PASS play active=true animation=Some("controller") frames=12 Some("Pong已启动。W / S 操作左侧球拍，R 重开")
已验证签名 plugins-v0.43.0
自动更新检查完成
PASS automatic updates respect rollback
PASS play active=false animation=None frames=0 Some("Upgrade pong 1.1.0 OK")
PASS play active=false animation=None frames=0 Some("Install tide-rescue 1.0.0 OK")
PASS play active=false animation=None frames=0 Some("潮汐救援 · 24 局对照 1252 → 2311 · 已采用")
PASS play active=true animation=Some("controller") frames=12 Some("已载入训练策略 · 12 回合合力救援，目标 85 分")
已添加 haiyue.swordsman，请在宿主形象菜单预览并启用
PASS signed avatar download
PASS play active=false animation=None frames=0 Some("Uninstall tide-rescue  OK")
PASS play active=false animation=None frames=0 Some("Uninstall pong  OK")
PASS play active=false animation=None frames=0 Some("暂未安装可玩游戏。输入 /play 插件中心 或 /play 更新目录 后查看可用游戏，或 /play 安装游戏 pong。另有 已安装游戏、升级游戏、回退游戏、卸载游戏。")
PASS private GitHub Releases, signature checks, WPF installation, upgrade, rollback, sandbox, training, uninstall
PASS background idle poll changed signed Pong 1.0.0 to 1.1.0 in 29.9 seconds; next check persisted
```

## 完整对局与作用域隔离

使用固定的 12 次模拟玩家操作。基础策略为 66 分，训练后为 73 分，仍低于 85 分目标。24 局对照分数由游戏自身计算，重复实验使用不同随机种子。该结果不能证明所有玩家的胜率都有改善。

```text
已连接 29 个游戏包
Install tide-rescue 1.0.0 OK
whale/fixture 基础策略 · 12 回合合力救援，目标 85 分
whale/fixture 直升机 2 号  /  搭档救援艇 1 号     本回合 +4 分
whale/fixture 直升机 4 号  /  搭档救援艇 2 号     本回合 +9 分
whale/fixture 直升机 1 号  /  搭档救援艇 1 号     本回合 +6 分
whale/fixture 直升机 5 号  /  搭档救援艇 3 号     本回合 +10 分
whale/fixture 直升机 2 号  /  搭档救援艇 2 号     本回合 +5 分
whale/fixture 直升机 1 号  /  搭档救援艇 1 号     本回合 +6 分
whale/fixture 直升机 3 号  /  搭档救援艇 3 号     本回合 +3 分
whale/fixture 直升机 5 号  /  搭档救援艇 3 号     本回合 +9 分
whale/fixture 直升机 4 号  /  搭档救援艇 3 号     本回合 +7 分
whale/fixture 直升机 2 号  /  搭档救援艇 5 号     本回合 +1 分
whale/fixture 直升机 3 号  /  搭档救援艇 5 号     本回合 +6 分
whale/fixture 返航补给 · 共 66 分，按 R 再来一次
PASS 12 player moves and 12 bot responses
潮汐救援 · 24 局对照 1293 → 2320 · 已采用
whale/fixture 已载入训练策略 · 12 回合合力救援，目标 85 分
whale/fixture 直升机 2 号  /  搭档救援艇 5 号     本回合 +5 分
whale/fixture 直升机 4 号  /  搭档救援艇 5 号     本回合 +9 分
whale/fixture 直升机 1 号  /  搭档救援艇 5 号     本回合 +12 分
whale/fixture 直升机 5 号  /  搭档救援艇 3 号     本回合 +8 分
whale/fixture 直升机 2 号  /  搭档救援艇 1 号     本回合 +7 分
whale/fixture 直升机 1 号  /  搭档救援艇 2 号     本回合 +10 分
whale/fixture 直升机 3 号  /  搭档救援艇 2 号     本回合 +6 分
whale/fixture 直升机 5 号  /  搭档救援艇 2 号     本回合 +9 分
whale/fixture 直升机 4 号  /  搭档救援艇 1 号     本回合 +6 分
whale/fixture 直升机 2 号  /  搭档救援艇 1 号     本回合 -1 分
whale/fixture 直升机 3 号  /  搭档救援艇 2 号     本回合 +3 分
whale/fixture 返航补给 · 共 73 分，按 R 再来一次
PASS 12 player moves and 12 bot responses
maple/fixture 基础策略 · 12 回合合力救援，目标 85 分
whale/other 基础策略 · 12 回合合力救援，目标 85 分
Uninstall tide-rescue  OK
PASS independent actor and project policies
```

## 构建和协议检查

```text
ℹ pass 3
[34mℹ pass 3[39m
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 61 passed; 0 failed; 54 ignored; 0 measured; 0 filtered out; finished in 5.39s
 Lerna (powered by Nx)   Successfully ran target test for 34 projects
PASS standalone pong
PASS standalone rubiks-cube
PASS standalone orbital-relay
PASS standalone tide-rescue
PASS play contains only shared components
PASS HTTP on-demand, corrupted upgrade isolation, upgrade, offline rollback, uninstall [
PASS avatar install
PASS avatar motion
PASS avatar reopen
PASS avatar restore
PASS avatar safe
```

另对当前发行签名做正反测试。验签成功，修改载荷、修改签名和过低的目录序号均被拒绝。打包和下载还验证了错误摘要、路径越界、重复成员、错误驱动和缺失回退版本等负例。

## 游戏矩阵

```text
PASS native request PASS play active=false animation=None frames=0 Some("Install rubiks-cube 1.0.1 OK\r\n请在陪玩菜单审查候选或安装提供方，下载不会自动授权运行。")
PASS native provider inspection 1.1.0
PASS game.2048 PASS play active=true animation=Some("controller") frames=12 Some("2048已启动。方向键接管，F2 交回桌宠")
PASS game.billiards-3d PASS play active=true animation=Some("controller") frames=12 Some("3D台球已启动。鼠标旋转视角瞄准，向下拖白球击出，我先开球，球停后换手")
PASS game.billiards PASS play active=true animation=Some("controller") frames=12 Some("台球已启动。鼠标向后拖白球击出，我先开球，每人一杆，等球停稳后换手")
PASS game.entanglement-path human opening, AI response and handoff 21 [ 'loading', 'paused', 'waiting', 'playing', 'waiting' ]
PASS game.frontline-fps PASS play active=true animation=Some("controller") frames=12 Some("前线交锋已启动。WASD 移动，点击画面锁定鼠标，左键射击，我控制离线队友")
PASS game.guobiao-mahjong PASS play active=true animation=Some("controller") frames=12 Some("国标雀局已启动。南位手牌，点击两次出牌，F2 在桌宠和内置 AI 之间交接东位")
PASS game.icosahedron-minesweeper PASS play active=true animation=Some("controller") frames=12 Some("球面扫雷已启动。拖动旋转，点击接管，F2 交还桌宠")
PASS game.ink-twin PASS play active=true animation=Some("controller") frames=12 Some("墨白双生已启动。方向键或拖动走墨线，H 提示，F2 手动接管白笔")
PASS game.match-3 PASS play active=true animation=Some("controller") frames=12 Some("晶核消消乐已启动。点击接管，R 重开，F2 交还桌宠")
PASS game.minesweeper PASS play active=true animation=Some("controller") frames=12 Some("扫雷已启动。点击接管，F2 交还桌宠")
PASS game.pong PASS play active=true animation=Some("controller") frames=12 Some("Pong已启动。W / S 操作左侧球拍，R 重开")
PASS game.sokoban-3d PASS play active=true animation=Some("controller") frames=12 Some("暖仓推箱子已启动。L 选关，方向键接管，F2 重新规划")
PASS game.spider-solitaire PASS play active=true animation=Some("controller") frames=12 Some("蜘蛛纸牌已启动。桌宠会自己跑去搬牌。F2 交接，P 暂停，G 换策略，N 新局")
PASS game.sudoku PASS play active=true animation=Some("controller") frames=12 Some("数独已启动。点击格子接管，F2 交还桌宠")
PASS game.tank-battle PASS play active=true animation=Some("controller") frames=12 Some("铁甲前线已启动。WASD 移动，J 开火")
PASS game.tetris PASS play active=true animation=Some("controller") frames=12 Some("俄罗斯方块已启动。方向键接管，空格硬降，F2 交还桌宠")
PASS driver training PASS play active=false animation=None frames=0 Some("潮汐救援 · 24 局对照 1288 → 2342 · 已采用")
PASS game.tide-rescue PASS play active=true animation=Some("controller") frames=12 Some("已载入训练策略 · 12 回合合力救援，目标 85 分")
PASS 29 game packages installed, verified and removed
```
