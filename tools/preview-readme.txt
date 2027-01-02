Servant P09   /   Windows x64 本地预览

如果已打开预览目录，双击 Guide.lnk 查看使用指南，双击 Pet.lnk 启动桌宠。
只想单独做表格或处理文字时，可直接打开 Office.lnk 或 Text.lnk。

第一次在另一份空白档案中安装
1. 使用 Windows x64 和 PowerShell 7.4 以上的 x64 版本。先核对来自可信来源的压缩包 SHA-256。这是本地构建，未作发行签名。
2. 将压缩包完整解压到新的空文件夹。不要直接运行解压目录里的 HaiyuePet.exe。
3. 在解压目录打开 PowerShell。只检查文件可运行
   pwsh -NoProfile -File .\Install.ps1 -VerifyOnly
   创建新预览请运行
   pwsh -NoProfile -File .\Install.ps1
4. 在输出的 Preview 路径所在目录打开 Guide.lnk。也可在资源管理器输入
   %LOCALAPPDATA%\Servant-Preview
   找到本次新建的 preview- 开头的子目录。安装后无需保留解压目录。使用生成的快捷方式，不要移动预览目录。
5. 点指南右上角按钮打开应用。示例需要自己复制、核对并发送。第一次可试 /tools 字数统计 你好小鲸

在安装后的预览目录运行 pwsh -NoProfile -File .\Start.ps1 -VerifyOnly 可以检查预览的固定文件，不检查聊天和记忆。
每次安装均创建独立预览。不会导入原有档案。预览程序、角色记忆、项目配对和生成的文件都在预览目录内。
卸载前请先撤销项目授权，备份要保留的文档和资料，再关闭相关程序并删除对应的 preview- 子目录。
桌面操作需选择窗口并确认。不要授权敏感窗口。如需连接 ChatGPT 的本地 Codex 工作会话，请打开 Projects.lnk。
先在桌宠发送 /tools 配对项目 work，在授权中心点刷新，核对后选中请求和方向，再点「接入工作会话」。
选择工作目录和会话编号。配对后保留同步窗口，在桌宠发送 /tools 监听项目 work。
发件需在窗口核对正文并单独确认，会使用目标会话的工具权限和模型额度。不支持普通云端聊天。
三个陪玩适配器和两个形象包随附。学习默认关闭。桌宠完整 AI 对话仍需要用户按需配置模型服务。
