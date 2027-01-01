# Servant Avatars

小鲸、小枫和凛的可安装形象包及动画原图。完整发布包位于 avatars 下，assets 保存原图与制作素材。

使用 PowerShell 7.4+ 执行以下命令，校验三个形象包并将安装源放到宿主旁边。

```powershell
./tools/package-avatars.ps1 -Destination ../Servant/dist/avatars
```

脚本也会在 dist/avatar-packs 生成独立压缩包。若目标包含内容不同的同名文件，脚本会中止。请使用干净的目标目录。安装和切换由宿主右键菜单完成，不会自动改动现有用户档案。

要进行原图或绑定验收，将环境变量 SERVANT_AVATAR_SOURCE 设为本项目的绝对路径，再按宿主 README 的可选测试说明运行。
