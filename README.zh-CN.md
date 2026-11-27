# LAN Desk

[English](README.md)

让 Windows 和 Mac 在同一张桌上协作。键鼠跨屏衔接，资源管理器和 Finder 双向拖文件，Mac 的声音送到插在 Windows 上的耳机。

**当前为源码预览。** 这是基于 [Oink 0.3.7](https://github.com/oinkvm/oink/releases/tag/v0.3.7) 的修改版，沿用上游的原生键鼠、拖文件、音频、加密配对和局域网自动发现。仓库已有源码和自动化检查，独立安装包和双机真机验证仍待完成。

## 在桌面上使用

1. 两端加入能互相访问的同一个局域网。打开「添加设备」配对，再按实际位置排列屏幕，让鼠标经过的边缘相接。
2. 在「桌面设置」里，先点「设 Windows 为音频出口」，再点「开启 Mac 转发」。耳机保持接在 Windows。麦克风单独控制。
3. 用小文件各拖一次，再放一段 Mac 视频确认声音进了 Windows 耳机。Mac 带走后再回到这个局域网，观察之前配对的设备是否重新上线。

两边使用应用自己的加密连接传文件，无需挂载共享目录或设置固定 IP。若路由器挡了发现广播但允许设备互访，可以手填当前 IP。Wi-Fi 开了客户端隔离时，需要换到允许设备互访的网络。

### 切换共享显示器

两台电脑运行支持切屏的 LAN Desk 并完成配对。右屏分别直连两台电脑，显示器和两个输入都须支持 DDC/CI。切屏走已有的加密直连，无需 SMB 共享或额外监听端口。

1. 让右屏先显示 Windows。在系统显示设置中扩展两块屏，将右屏设为主屏并排在左屏右侧。在「桌面设置 → 切换共享显示器」选择已配对的 Mac，填两个输入编号并保存。
2. 用显示器菜单切到 Mac。Apple 芯片 Mac 需要 [m1ddc](https://github.com/waydabber/m1ddc)。在 Mac 的「桌面设置」填同一组输入编号。如果有多块可控外屏，用 `m1ddc display list detailed` 查出共享屏的 System UUID 并填入。
3. 在 Mac 点「切回 Windows」，再从 Windows 点「切到 Mac」。右屏显示 Mac 时 Windows 只使用左屏。切回后，Windows 恢复双屏和右侧主屏。

DP 1 和 DP 2 常用编号 15、16。Mac 合盖使用时需要保持电源和网络可用。若切屏结果无法确认，可在显示器菜单手动选输入，并在 Windows 显示设置中恢复布局。

## 开发与现状

技术栈为 Tauri、React 和 Rust。工具版本见 [package.json](package.json) 和 [rust-toolchain.toml](rust-toolchain.toml)。

~~~sh
npm ci
npm run -w apps/oink typecheck
npm run -w apps/oink test
npm run -w apps/oink build
~~~

浏览器开发预览用于检查界面。原生功能需要带平台权限的桌面程序。首轮真机目标是 Windows 11 x64 和 macOS 14.2 以上的 Apple 芯片 Mac。离开 Wi-Fi、回到原网络、换了 IP 后的自动重连属于真机验证计划。

双向拖放、单向音频和换 IP 重连的验收步骤见[真机验证文档](docs/hardware-validation.md)。

## 署名与许可证

LAN Desk 是 Oink 的修改版，基于上游提交 `3e663a654b328193cef072972d4f26e32846cd09`。原项目作者及第三方署名保留在 [NOTICE](NOTICE) 和 [第三方许可证清单](THIRD_PARTY_LICENSES.md)。源码遵循 [GPL-3.0-only](LICENSE) 与[附加条款](LICENSE-ADDITIONAL-TERMS.md)。
