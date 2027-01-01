# 形象素材制作

`assets/` 保存原图和原始动作。小鲸、小枫和凛的可安装资源分别保存在上级目录的 `avatars/<角色>/content/`。普通打包在仓库根目录运行 `npm run build:avatars`。

本目录中的命令用于维护原始素材和衔接宿主测试。使用 PowerShell 7.4+，在 authoring 目录执行。若需要生成或核对原始 HYA，须在同级工程 Engine 安装可解析的 @haiyue/animation-spec 依赖。

```powershell
node --conditions=import tools/daily.mjs ../../Engine --check
./tools/package-avatars.ps1
$env:SERVANT_AVATAR_SOURCE=(Get-Location).Path
```

`package-avatars.ps1` 把三个形象的 content 目录复制到此处的 `avatars/haiyue.*` 测试目录，供宿主的原图和绑定测试使用。若已有同名文件且数据不一致会中止。也可指定干净的绝对路径作为 -Destination，安装源不包含 npm 元数据。

`tools/swordsman.mjs` 用于重新生成凛，`tools/export-avatars.mjs` 在图集准备完成后重新绑定小鲸和小枫。它们会覆盖 content 内对应的制作结果，请先确认工作区状态，完成后从仓库根目录执行 `npm run validate` 并实际查看动作。
