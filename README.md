<p align="center">
  <img src="assets/rustsnap-readme.png" alt="RustSnap v1.7.6 interface" width="1100">
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">中文</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>
</p>

<h1 align="center">RustSnap</h1>
<p align="center"><strong>Move, resize, and arrange Windows with your mouse and keyboard.</strong></p>
<p align="center">A configurable window-control utility written in Rust.</p>

## Download

Open the **Releases** tab and download the latest stable Windows build. Release notes and the matching version number are published with each build.

## What RustSnap does

RustSnap brings window movement, resizing, and snapping into one configurable app. It follows ideas from AltSnap and adds its own settings, layouts, tray controls, themes, and translated interface.

## Features

- Move and resize windows with configurable mouse buttons and keyboard modifiers.
- Snap windows to screen and window edges.
- Build per-monitor SnapZone layouts.
- Configure SNAPAERO edges and dividers.
- Assign mouse actions and hotkeys; manage window exclusion lists.
- Control the app from the system tray.
- Choose from four themes and eight interface languages.

## Install and run

1. Download the latest stable build from **Releases**.
2. Run the Windows executable.
3. Configure the controls in the app tabs.

Administrator rights are needed to control windows that are themselves running with elevated privileges. RustSnap can still control ordinary windows without elevation.

## Updates

The planned updater will check the latest stable GitHub release and show an **Update** button when a newer version is available. It will show release notes, verify the downloaded file with SHA-256, preserve settings, and restart RustSnap after applying the update. A GitHub Actions release workflow and updater helper must be published before this feature can be enabled.

## Help and feedback

When reporting a problem, include the RustSnap version, Windows version, and steps to reproduce it. Remove personal data from configuration files and logs before attaching them.

<p align="center"><strong><a href="https://boosty.to/qeniyt/donate">💜 Donate on Boosty</a></strong> · <strong><a href="https://ko-fi.com/qeniyt">☕ Support on Ko-fi</a></strong></p>


## License and credits

RustSnap is a Rust implementation with features inspired by [AltSnap](https://github.com/RamonUnch/AltSnap). The current Cargo metadata declares `GPL-3.0-or-later`. The repository should include the corresponding license text and upstream notices before public release.
