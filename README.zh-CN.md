<p align="center">
  <a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">中文</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>
</p>

<h1 align="center">RustSnap</h1>
<p align="center"><strong>使用鼠标和键盘移动、调整和排列 Windows 窗口。</strong></p>
<p align="center">一款使用 Rust 编写、可自定义的窗口管理工具。</p>

## 下载

打开 **Releases** 标签页，下载最新的 Windows 稳定版。每个版本都会附带版本号和更新说明。

## RustSnap 的功能

RustSnap 将窗口移动、调整大小和贴靠功能整合到一个可配置的应用中。它借鉴了 AltSnap 的理念，并加入了自己的设置、布局、系统托盘控制、主题和多语言界面。

## 功能

- 使用可配置的鼠标按键和键盘修饰键移动或调整窗口大小。
- 将窗口贴靠到屏幕边缘或其他窗口边缘。
- 为每台显示器创建 SnapZone 布局。
- 配置 SNAPAERO 边缘和分隔线。
- 设置鼠标操作和快捷键，并管理窗口排除列表。
- 从系统托盘控制应用。
- 使用四种主题和八种界面语言。

## 安装和运行

1. 从 **Releases** 下载最新稳定版。
2. 运行 Windows 可执行文件。
3. 在应用标签页中配置操作方式。

控制以提升权限运行的窗口时需要管理员权限。普通窗口无需提升权限也可以由 RustSnap 控制。

## 更新

计划中的更新程序会检查 GitHub 上的最新稳定版，并在发现新版本时显示**更新**按钮。它会显示版本说明、通过 SHA-256 校验下载文件、保留设置，并在更新后重新启动 RustSnap。启用该功能前还需要发布 GitHub Actions 构建流程和更新辅助程序。

## 帮助与反馈

报告问题时，请提供 RustSnap 版本、Windows 版本和复现步骤。附加配置文件或日志前，请先删除个人信息。

<p align="center"><strong><a href="https://boosty.to/qeniyt/donate">💜 Donate on Boosty</a></strong> · <strong><a href="https://ko-fi.com/qeniyt">☕ Support on Ko-fi</a></strong></p>


## 许可证与致谢

RustSnap 是使用 Rust 编写、包含受 [AltSnap](https://github.com/RamonUnch/AltSnap) 启发功能的实现。当前 Cargo 元数据声明许可证为 `GPL-3.0-or-later`。公开发布前，仓库应包含完整许可证文本和上游项目声明。
