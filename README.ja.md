<div align="center">

# 🎙️ Nyvox

### ホットキーを押す → 話す → テキストがカーソル位置に。どんなアプリでも。

**速くて、プライベートで、妥協のないデスクトップ全体の音声入力レイヤー。**

[English](./README.md) · [繁體中文](./README.zh-TW.md) · [简体中文](./README.zh-CN.md) · 日本語 · [Español](./README.es.md)

![status](https://img.shields.io/badge/status-MVP-orange)
![platform](https://img.shields.io/badge/platform-macOS%20primary%20%7C%20Windows%20in%20progress-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.85+-CE412B?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![license](https://img.shields.io/badge/license-MIT-green)

</div>

---

## Nyvox とは

Nyvox は**デスクトップのどこでも**音声をテキストに変えます。ホットキーを押しながら話すと、認識結果がカーソルのあるフィールドにそのまま入力されます —— エディタ、ブラウザ、チャット、ターミナルでも。ウィンドウを切り替える必要も、コピー＆ペーストも不要です。

内部は本格的なツールとして設計されています：**Rust コア**＋ **Tauri + React** シェルで、認識・音声区間検出（VAD）・テキスト挿入・設定保存はすべて差し替え可能な trait です。認識エンジンの交換やプラットフォームの追加も、コアに触れずに行えます。

- ⚡ **即時** —— ストリーミングの partial が話しながら表示され、話し終えるとほぼ同時に入力されます。
- 🛟 **言葉を失わない** —— 認識済みのテキストは**決して無言で失われません**。挿入に失敗してもテキストは保持され、ワンタップでコピー／再試行できます。
- 🎯 **狙った場所に入力** —— キーボードイベントでカーソル位置に直接挿入し、自分の設定ウィンドウには決して入力しません。
- 🔒 **デフォルトでプライベート** —— API キーは macOS Keychain に保存、認識エンドポイントはあなたが選択、元音声は認識後に破棄。
- 🌍 **あなたの言語で** —— 画面は **English・繁體中文・简体中文・日本語・Español** に完全ローカライズ。システム言語に従い、手動で切り替えも可能。
- 🪶 **邪魔をしない** —— フローティング HUD は音声セッション中のみ表示され、それ以外は Nyvox はメニューバーに静かに常駐します。

## 仕組み

```mermaid
flowchart LR
    HK([グローバルホットキー]) --> CAP[マイク取り込み<br/>cpal · VAD]
    CAP --> ENG[OpenAI-compatible<br/>認識エンジン<br/>SSE ストリーミング / batch]
    ENG --> POST[後処理<br/>句読点 · 言語]
    POST --> OUT{出力}
    OUT -->|auto-insert primary| CG[CGEvent / native input<br/>カーソル位置に挿入]
    OUT -->|explicit recovery| CB[コピー / retry paste<br/>クリップボード復旧]
    CAP -. 音量/状態 .-> HUD[[フローティング HUD]]
    ENG -. partial .-> HUD
```

## 主な特徴

| | |
|---|---|
| 🧩 **モジュール式コア** | 認識エンジン・VAD・テキスト挿入・設定保存はすべて差し替え可能な trait。プラットフォーム非依存のロジックは `nyvox-core` に集約。 |
| 🔌 **差し替え可能な認識** | MVP は OpenAI 互換のクラウド認識（SSE streaming、弱い SSE では batch へ自動フォールバック）。オンデバイス認識（Whisper.cpp など）は今後の予定。 |
| ⌨️ **柔軟なホットキー** | 全プラットフォームで組み合わせに対応。macOS では単独の **右 Command／右 Option／右 Control** を押し続け起動キーとして使用可能。取得時に検証し、危険・誤操作しやすい設定を防止。 |
| 🖥️ **プラットフォーム adapter** | macOS は Accessibility / CGEvent による直接挿入。Windows は SendInput Unicode 経路（対応中）。 |
| 🛡️ **フェイルセーフ** | セキュア入力検出や挿入失敗時はテキストを保持し、HUD の復旧カード（コピー / ⌘V 再試行、クリップボードの保存・復元を分離）へ。 |
| 🪟 **フローティング HUD** | 枠なし・常に最前面のウィンドウ。セッション中のみ表示し、リアルタイムの音量と認識テキストを表示。 |
| 🌍 **5 言語 UI** | English・繁體中文・简体中文・日本語・Español —— メニューバー項目までローカライズ。システム言語に従い手動切り替えも可能。 |
| 🧭 **権限ガイド** | 対話的なオンボーディング：システムプロンプトを起動し、Nyvox を一覧に追加、対応するプライバシー設定を直接開きます。 |

## アーキテクチャ

```
nyvox/
├── crates/
│   ├── nyvox-core/            # プラットフォーム非依存コア: audio、VAD、engine trait、insertion、session、settings、post-processing
│   ├── nyvox-engine-openai/   # OpenAI 互換の認識エンジン (SSE streaming + batch fallback)
│   └── nyvox-platform-macos/  # macOS adapter: CGEvent 挿入、権限の検出/要求、クリップボード分離、マイク
├── src-tauri/                 # Tauri シェル: IPC コマンド、capture runtime、HUD ライフサイクル、グローバルホットキー、メニューバー
├── ui/                        # React 19 フロントエンド: フローティング HUD + サイドバー設定 + オンボーディング + i18n catalog
└── openspec/                  # spec-driven の信頼できる情報源: capability の振る舞い契約と変更
```

**スタック:** Rust 1.85 · Tauri 2 · React 19 · TypeScript · Vite · cpal（音声）· reqwest（HTTP/SSE）

## 開発を始める

### 必要環境

- macOS（Apple Silicon または Intel）+ Xcode Command Line Tools
- Rust ≥ 1.85 · Node ≥ 20（推奨 24）· pnpm ≥ 10

### インストールと起動

```bash
pnpm install          # @tauri-apps/cli とフロントエンド依存を導入（workspace）
pnpm tauri dev        # Nyvox を起動（フロント HMR + Rust 自動リビルド）
```

### パッケージ化

```bash
pnpm tauri build      # src-tauri/target/release/bundle/ に .app / .dmg を生成
```

### 検証

```bash
cargo test --workspace        # Rust テスト
cargo clippy --workspace      # lint（warning ゼロが目標）
pnpm --dir ui build           # フロントの型チェック + ビルド
openspec validate --strict    # spec 契約の検証
```

## macOS の権限

| 権限 | 用途 | 必要性 |
|------|------|--------|
| **Microphone** | 音声の取り込み | 必須 |
| **Accessibility** | CGEvent でアクティブなアプリにテキスト挿入 | auto-insert に必須（clipboard-only では不要） |
| **Input Monitoring** | 低レベルホットキー（単独の右修飾キー起動など） | 低レベル設定のみ必要 |

アプリ内のオンボーディングが権限付与を案内します：ボタンでシステムプロンプトを起動し、**Nyvox を一覧に自動追加**します。あとはスイッチを入れるだけです（最近の macOS ではドラッグ＆ドロップ不要）。

> **開発のヒント:** `tauri dev` は ad-hoc 署名のバイナリを実行するため、Accessibility の許可はリビルドごとにリセットされます。最も簡単なのは**ターミナル**を「アクセシビリティ」に追加し、そこから `pnpm tauri dev` を起動する方法です（子プロセスがターミナルの安定した許可を継承します）。Nyvox の通常動作は auto-insert first で、クリップボードは明示的な copy/retry recovery のみに使われます。

## プライバシー

- API キーは **macOS Keychain**（release）／ローカルファイル（dev）に保存され、通常の設定ファイルには書き込まれません。
- 音声は**あなたが設定した** OpenAI 互換エンドポイントに送られて認識されます。UI は常にサニタイズ済みのエンドポイントホストを表示します。
- 元音声はデフォルトで**保持しません**。診断データに元音声・API キー・対象アプリの内容は含まれません。

## プロジェクトの状況

MVP のコア経路（ホットキー → 録音 → ストリーミング認識 → カーソル位置へ挿入）は **macOS** を主要リリース対象としています。Windows は一部の adapter/runtime 機能を備えていますが、互換性ゲートが必要です。**Non-goals（本フェーズ対象外）:** InputMethodKit、オンデバイス認識、preview-first 編集、複数セグメント挿入。

## Spec-driven 開発

振る舞いの信頼できる情報源は `openspec/` です。各 capability に振る舞い契約（spec）があり、各変更は proposal → design → tasks → specs delta の流れで進み、マージ後に `openspec/specs/` へアーカイブされます。

## ドキュメント

- [アーキテクチャ](./ARCHITECTURE.md)
- [ロードマップ](./ROADMAP.md)
- [OpenSpec の capability 契約と変更](./openspec/)

## ライセンス

[MIT](./Cargo.toml)
