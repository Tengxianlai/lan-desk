# LAN Desk

[English](README.md)

让 Windows 和 Mac 在同一张桌上协作。键鼠跨屏衔接，资源管理器和 Finder 双向拖文件，Mac 的声音送到插在 Windows 上的耳机。

**当前为源码预览。** 这是基于 [Oink 0.3.7](https://github.com/oinkvm/oink/releases/tag/v0.3.7) 的修改版，沿用上游的原生键鼠、拖文件、音频、加密配对和局域网自动发现。仓库已有源码和自动化检查，独立安装包和双机真机验证仍待完成。

## 在桌面上使用

1. 两端加入能互相访问的同一个局域网。打开「添加设备」配对，再按实际位置排列屏幕，让鼠标经过的边缘相接。
2. 在「桌面设置」里，先点「设 Windows 为音频出口」，再点「开启 Mac 转发」。耳机保持接在 Windows。麦克风单独控制。
3. 用小文件各拖一次，再放一段 Mac 视频确认声音进了 Windows 耳机。Mac 带走后再回到这个局域网，观察之前配对的设备是否重新上线。

两边使用应用自己的加密连接传文件，无需挂载共享目录或设置固定 IP。若路由器挡了发现广播但允许设备互访，可以手填当前 IP。Wi-Fi 开了客户端隔离时，需要换到允许设备互访的网络。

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
