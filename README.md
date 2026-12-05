<div align="center">

<img src="assets/icon.png" alt="petit logo" width="128" height="128" />

# petit

**A little controller-first utility for your desktop.**

Simple. Configurable. Ready to use.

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
  <a href="#why">Why?</a> ·
  <a href="#features">Features</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#philosophy">Philosophy</a> ·
  <a href="#disclaimer">Disclaimer</a> ·
  <a href="#license">License</a>
</p>

<br />

<img src="assets/screenshots/gui-en.jpg" alt="petit GUI (English)" width="88%" />

</div>

---

## Why?

- I wanna play Petit Planet.
- The game looks controller-first, but somehow has no controller support.
- I don't wanna think.
- `import antigravity`
- Start vibing and test Google's new model.
- Ask customer support about controller mapping.
- They told me not to use third-party software.
- Sad.
- Well, might as well put it on GitHub.

## Features

- 🎮 Gamepad-to-keyboard and mouse mapping
- 🖥️ GUI, TUI and CLI
- ⚡ Automatic profile switching based on the foreground application
- 📦 Sensible defaults, ready to use out of the box
- ⚙️ Customizable TOML configuration
- 🌐 English, 简体中文 and 日本語

<details>
<summary>📸 More Screenshots (简体中文 / 日本語)</summary>

<br />

<p align="center">
  <img src="assets/screenshots/gui-zh.jpg" alt="petit GUI (简体中文)" width="48%" />
  <img src="assets/screenshots/gui-ja.jpg" alt="petit GUI (日本語)" width="48%" />
</p>

</details>

## Quick Start

```bash
# Launch the GUI (default; loads config.toml or built-in Desktop defaults)
petit
petit gui [config.toml]

# Launch the terminal UI (ratatui + crossterm)
petit tui [config.toml]

# Run headless in CLI mode
petit cli [config.toml]

# Generate a starter config.toml / list connected gamepads
petit init
petit list
```

> Or build & run from source with `cargo run -- gui` / `cargo run -- tui` / `cargo run -- cli`.

## Philosophy

**Controller-first. Configuration-optional.**

You shouldn't have to spend half an hour configuring a controller just to use it.

## Is this a serious project?

Not really.

This is a vibe product written in Rust using Google Antigravity. I haven't fully reviewed the code yet. Maybe I will someday.

It's not a rewrite of JoyToKey or AntiMicroX, nor is it trying to replace them.

If you find it useful and want to turn it into something more serious, like ArtCraft, contributions are welcome.

## Disclaimer

This is an experimental utility. It is not affiliated with Petit Planet or HoYoverse.

Please respect the rules of any game or application you use it with.

## Why the name?

*Petit* means small in French.

And, obviously, Petit Planet.

It was supposed to be a little tool, anyway.

## License

Released under the [MIT License](LICENSE).

---

<div align="center">

Just for fun :3

**I was just testing the model!**

</div>
