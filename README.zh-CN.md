<div align="center">

<img src="assets/icon.png" alt="petit logo" width="128" height="128" />

# petit

**一个为桌面打造的、手柄优先的小工具。**

简单。可配置。开箱即用。

<p>
  <a href="README.md">English</a> |
  <a href="README.zh-CN.md">简体中文</a> |
  <a href="README.ja-JP.md">日本語</a>
</p>

<p>
  <img src="https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Config-TOML-blue?logo=toml&logoColor=white" alt="TOML" />
  <img src="https://img.shields.io/badge/Interface-GUI%20%7C%20TUI%20%7C%20CLI-5865F2" alt="GUI TUI CLI" />
  <img src="https://img.shields.io/badge/Platform-Windows-0078D6?logo=windows&logoColor=white" alt="Windows" />
  <img src="https://img.shields.io/badge/i18n-EN%20%7C%20%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87%20%7C%20%E6%97%A5%E6%9C%AC%E8%AA%9E-2ea44f" alt="i18n" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT" /></a>
</p>

<p>
  <a href="#为什么做这个">为什么？</a> ·
  <a href="#特性">特性</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#设计理念">设计理念</a> ·
  <a href="#免责声明">免责声明</a> ·
  <a href="#开源协议">开源协议</a>
</p>

<br />

<img src="assets/screenshots/gui-zh.jpg" alt="petit GUI (简体中文)" width="88%" />

</div>

---

## 为什么做这个？

- 我想玩《星布谷地》（Petit Planet）。
- 这游戏看起来明明是手柄优先的，结果居然没有手柄支持。
- 我不想动脑子。
- `import antigravity`
- 开始 vibe coding，顺便测测 Google 的新模型。
- 问了下客服能不能用手柄映射。
- 客服让我不要用第三方软件。
- 难过。
- 算了，干脆发到 GitHub 上吧。

## 特性

- 🎮 手柄到键盘和鼠标的实时映射
- 🖥️ 同时支持 GUI、TUI 和 CLI
- ⚡ 根据当前前台应用自动快速切换配置（Mode Fast Switch）
- 📦 合理的默认预设（Desktop / Navigation / Disabled），开箱即用
- ⚙️ 简洁可定制的 TOML 配置文件
- 🌐 支持 English、简体中文 与 日本語

<details>
<summary>📸 更多截图 (English / 日本語)</summary>

<br />

<p align="center">
  <img src="assets/screenshots/gui-en.jpg" alt="petit GUI (English)" width="48%" />
  <img src="assets/screenshots/gui-ja.jpg" alt="petit GUI (日本語)" width="48%" />
</p>

</details>

## 快速开始

```bash
# 启动 GUI（默认模式；加载 config.toml 或内置 Desktop 预设）
petit
petit gui [config.toml]

# 启动终端 TUI 界面（ratatui + crossterm）
petit tui [config.toml]

# 无界面命令行模式运行
petit cli [config.toml]

# 生成默认 config.toml 模板 / 查看已连接手柄
petit init
petit list
```

> 从源码运行可使用 `cargo run -- gui` / `cargo run -- tui` / `cargo run -- cli`。

## 设计理念

**手柄优先，配置可选。**

你不应该为了用一下手柄，先花半个小时去折腾配置。

## 这是个严肃的项目吗？

不算吧。

这是一个用 Google Antigravity 写出来的 Rust vibe 作品。我自己都还没完整审过全部代码，也许以后某天会看吧。

它不是 JoyToKey 或 AntiMicroX 的重写版，也没有打算取代它们。

如果你觉得它有用，想把它做成一个像 ArtCraft 那样更严肃的项目，欢迎提 PR 一起折腾。

## 免责声明

这是一个实验性小工具，与《星布谷地》（Petit Planet）或米哈游 / HoYoverse 没有任何关联。

请遵守你所使用的任何游戏或软件的用户协议与规则。

## 为什么叫 petit？

*Petit* 在法语里是“小”的意思。

而且，显而易见，也来自《星布谷地》的英文名 *Petit Planet*。

反正它本来也就只是个小工具嘛。

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。

---

<div align="center">

Just for fun :3

**我真的只是在测模型！**

</div>
