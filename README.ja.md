<p align="center">
  <a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">中文</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>
</p>

<h1 align="center">RustSnap</h1>
<p align="center"><strong>マウスとキーボードで Windows のウィンドウを移動、サイズ変更、整列できます。</strong></p>
<p align="center">Rust で開発された、設定可能なウィンドウ操作ユーティリティです。</p>

## ダウンロード

**Releases** タブを開き、最新の Windows 安定版をダウンロードしてください。各リリースにはバージョン番号と変更内容が記載されています。

## RustSnap について

RustSnap は、ウィンドウの移動、サイズ変更、スナップをひとつの設定可能なアプリにまとめます。AltSnap のアイデアを参考にしながら、独自の設定、レイアウト、トレイ操作、テーマ、翻訳を追加しています。

## 機能

- 設定可能なマウスボタンとキーボード修飾キーでウィンドウを移動、サイズ変更。
- 画面や他のウィンドウの端にスナップ。
- モニターごとの SnapZone レイアウトを作成。
- SNAPAERO の端と分割線を設定。
- マウス操作とホットキーを割り当て、除外リストを管理。
- システムトレイからアプリを操作。
- 4 種類のテーマと 8 種類の UI 言語。

## インストールと起動

1. **Releases** から最新の安定版をダウンロードします。
2. Windows 実行ファイルを起動します。
3. アプリの各タブで操作を設定します。

管理者権限で実行されているウィンドウを操作するには、管理者権限が必要です。通常のウィンドウは昇格なしでも操作できます。

## 更新

予定しているアップデーターは GitHub の最新安定版を確認し、新しいバージョンがあれば **更新** ボタンを表示します。変更内容を表示し、ダウンロードしたファイルを SHA-256 で検証してから設定を保持したまま更新し、RustSnap を再起動します。この機能を有効にするには、GitHub Actions のリリースワークフローと更新用ヘルパーの公開が必要です。

<p align="center"><strong><a href="https://boosty.to/qeniyt/donate">💜 Donate on Boosty</a></strong> · <strong><a href="https://ko-fi.com/qeniyt">☕ Support on Ko-fi</a></strong></p>


## ヘルプとフィードバック

問題を報告するときは、RustSnap と Windows のバージョン、再現手順を記載してください。設定ファイルやログを添付する前に、個人情報を削除してください。

## ライセンスとクレジット

RustSnap は [AltSnap](https://github.com/RamonUnch/AltSnap) に着想を得た機能を含む Rust 実装です。現在の Cargo メタデータでは `GPL-3.0-or-later` が宣言されています。公開前にライセンス全文と上流プロジェクトの告知をリポジトリに追加してください。
