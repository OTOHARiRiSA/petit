<div align="center">

<img src="assets/icon.png" alt="petit logo" width="128" height="128" />

# petit

**デスクトップのための、ちいさなコントローラーファースト・ユーティリティ。**

シンプル。カスタマイズ可能。すぐに使える。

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
  <a href="#なぜ作ったのか">なぜ？</a> ·
  <a href="#主な機能">機能</a> ·
  <a href="#クイックスタート">クイックスタート</a> ·
  <a href="#コンセプト">コンセプト</a> ·
  <a href="#免責事項">免責事項</a> ·
  <a href="#ライセンス">ライセンス</a>
</p>

<br />

<img src="assets/screenshots/gui-ja.jpg" alt="petit GUI (日本語)" width="88%" />

</div>

---

## なぜ作ったのか？

- 『プチプラネット』（Petit Planet）を遊びたかった。
- どう見てもコントローラー前提っぽいのに、なぜかコントローラー非対応だった。
- 考えるのが面倒だった。
- `import antigravity`
- とりあえずバイブスで作って、Google の新モデルを試してみた。
- カスタマーサポートにコントローラーマッピングについて問い合わせた。
- サードパーティ製ソフトは使わないでと言われた。
- かなしい。
- まあ、せっかくなので GitHub に置いておくことにした。

## 主な機能

- 🎮 ゲームパッドからキーボード＆マウスへのリアルタイムマッピング
- 🖥️ GUI・TUI・CLI の 3 モード対応
- ⚡ 前面アプリに応じた自動プロファイル切替（Mode Fast Switch）
- 📦 すぐ使える内蔵プリセット（Desktop / Navigation / Disabled）
- ⚙️ 分かりやすくカスタマイズ可能な TOML 設定
- 🌐 English・简体中文・日本語 対応

<details>
<summary>📸 その他のスクリーンショット (English / 简体中文)</summary>

<br />

<p align="center">
  <img src="assets/screenshots/gui-en.jpg" alt="petit GUI (English)" width="48%" />
  <img src="assets/screenshots/gui-zh.jpg" alt="petit GUI (简体中文)" width="48%" />
</p>

</details>

## クイックスタート

```bash
# GUI を起動（既定；config.toml または内蔵 Desktop プリセットを読み込み）
petit
petit gui [config.toml]

# ターミナル UI（ratatui + crossterm）を起動
petit tui [config.toml]

# ヘッドレス CLI モードで実行
petit cli [config.toml]

# 既定の config.toml を生成 / 接続中のコントローラー一覧を表示
petit init
petit list
```

> ソースから実行する場合は `cargo run -- gui` / `cargo run -- tui` / `cargo run -- cli` を使用してください。

## コンセプト

**Controller-first. Configuration-optional.**

コントローラーを使うだけのために、30 分も設定に時間をかけるべきではありません。

## これは本気のプロジェクト？

あんまり。

Google Antigravity を使って Rust で書いたバイブス製ツールです。コード全体もまだちゃんとレビューしていません。そのうち見るかも。

JoyToKey や AntiMicroX の置き換えや書き直しを目指しているわけではありません。

もし便利だと感じて、ArtCraft のようにもっと本格的なプロジェクトへ育てたい方がいれば、コントリビューションは大歓迎です。

## 免責事項

これは実験的なユーティリティであり、『プチプラネット』（Petit Planet）や HoYoverse とは一切関係ありません。

ご利用の際は、各ゲームやアプリケーションの規約・ルールを尊重してください。

## 名前の由来

*Petit* はフランス語で「小さい」という意味です。

そしてもちろん、『プチプラネット』（*Petit Planet*）から。

どのみち、ちいさなツールのつもりだったので。

## ライセンス

[MIT License](LICENSE) の下で公開されています。

---

<div align="center">

Just for fun :3

**本当にモデルをテストしていただけなんです！**

</div>
