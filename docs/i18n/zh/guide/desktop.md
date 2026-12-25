# 桌面应用

桌面应用包含全部功能，装好即可使用。请从[发布页面](https://github.com/muttlabs/openmule/releases)下载。像 `0.2.0-rc.1` 这样的版本是测试版；除非你想帮忙测试，否则请选最新的正式版。

安装程序没有使用 Apple 或 Microsoft 的付费证书签名（每年要花数百美元），所以系统会要求你确认第一次启动。

## Windows

支持 Windows 10 和 11。

1. 下载 `openmule_<version>_x64-setup.exe`，Arm 设备请下载 `_arm64-setup.exe`。x64 还提供 `.msi`，用于集中管理的安装。
2. 运行它。如果 SmartScreen 提示 *Windows 已保护你的电脑*，点击 **更多信息**，再点击 **仍要运行**。
3. Windows 防火墙询问时，允许 openmule 使用专用网络和公用网络，这样别人才能连接到你。

如果缺少 Microsoft Edge WebView2，安装程序会自动添加。

## macOS

1. Apple 芯片（M1 及更新）下载 `openmule_<version>_aarch64.dmg`，Intel 下载 `_x64.dmg`。
2. 打开它，把 **openmule** 拖到 **应用程序**。
3. 打开 openmule。macOS 会说无法验证开发者：点击 **完成**，进入 **系统设置 → 隐私与安全性**，向下滚动并点击 **仍要打开**。

只需做一次。如果 macOS 说应用 *已损坏，无法打开*，请在“终端”中运行下面的命令，然后再打开：

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| 格式 | 适用于 | 安装 |
|---|---|---|
| `.AppImage` | 任何发行版 | `chmod +x openmule_*.AppImage`，然后运行 |
| `.deb` | Debian、Ubuntu、Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora、openSUSE… | `sudo dnf install ./openmule-*.rpm` |

应用需要 WebKitGTK 4.1，`.deb` 和 `.rpm` 软件包会自动安装它。

## 关闭与退出

关闭窗口后，openmule 仍在系统托盘（macOS 为菜单栏）中运行，下载不会中断。要停止它，请在托盘图标的菜单中选择 **Quit**。

第一次启动之后，在浏览器中点击的 `ed2k://` 链接会在 openmule 中打开。

在 **设置 → 常规** 中，可以让 openmule 在登录时自动在托盘中打开，并在传输文件时让电脑保持唤醒。

接下来：[第一步](first-steps.md)。
