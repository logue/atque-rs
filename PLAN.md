# PLAN.md

> Working specification hub for AI discussions and implementation.

## 1. 🧾 Meta

- Project: Atque-rs（Atque の Rust 移植）
- Owner: Logue
- Updated: 2026-12-13
- Status: `Draft`

## 2. 💡 Draft Spec

### 2.1. Background

Marathon / Aleph One シナリオの分割・結合ユーティリティである [Atque](https://codeberg.org/treellama/atque)（2026年7月時点の C++17 / v2.0 ベース）と互換の機能を Rust でフルスクラッチ実装し、モダンなツールチェーンとして再構築する。

- **上流**: <https://codeberg.org/treellama/atque>（GitHub ミラー: <https://github.com/treellama/atque>。Copyright Gregory Smith、GPL-2.0）
- **ゲームランタイム**: [Aleph One](https://github.com/Aleph-One-Marathon/alephone)（GPL-3.0）。データの解釈（WAD の読み込み、ターミナル制御タグの扱い等）の正とする。
- **本プロジェクトのライセンス**: 現時点では MIT（上流のコードを移植・流用せず、フルスクラッチで実装するため）。詳細は §2.6 を参照。

### 2.2. Goal / Philosophy

- **関心の分離 (Separation of Concerns)**: バイナリ解析・変換のコアロジックと、入出力インターフェース（CLI / Wasm / Tauri デスクトップアプリ）を完全に分離する。annealer と同じく単一クレート `atque` とし、コアは常にビルドされるライブラリ部分、インターフェースは Cargo feature（`cli` / `wasm`）で切り替える。コアモジュールは feature に依存しない（`clap` や `wasm-bindgen` を参照しない）。
- **非破壊ラウンドトリップ (Non-Destructive Roundtrip)**: Chisel 等による特殊ハック（複数液体メディアの `medi` チャンク等）をサニタイズで破壊せず、未変更チャンクおよび未知のディスクリプタを生バイト列のまま保持する。
- **マルチエンコーディング透過処理**: UTF-8 を標準の内部表現としつつ、従来の MacJapanese（Apple 拡張 Shift_JIS）および MacRoman との双方向変換・自動判別をコア層で完結させる。
- **Web ブラウザ完結動作 (Wasm First)**: ファイルシステムに依存しないインメモリ処理（`&[u8]` ⇄ 構造化データ / バイナリ）をコアの基本設計とし、ブラウザ版「Durandal Terminal Browser」や AI 翻訳パイプラインへそのまま組み込めるようにする。

### 2.3. Scope

- コア（`crates/atque` のライブラリ部分）: WAD2 / MacBinary / リソース（TERM, STR#, MML, `medi`, PICT, CLUT）の解析・シリアライズ、文字コード変換
- `cli` feature: ネイティブ `atque` コマンド（split / merge）
- `wasm` feature: 同期 Wasm API（`packages/atque` で TypeScript バインディングとして公開）
- Tauri デスクトップアプリ（`apps/desktop`）: GUI での split / merge。npm パッケージ側には CLI を持たず、コマンドライン用途はネイティブ `atque` CLI、GUI 用途は Tauri が担う。
- Web Components `<marathon-terminal-viewer>`（Durandal Terminal Browser）

### 2.4. Out of scope

- npm パッケージ（`packages/atque`）での CLI 提供（annealer の `cli.ts` に相当するものは作らない）
- UTF-8 版シナリオバイナリの規格策定・出力（将来の拡張候補。コアの API はこれを阻害しない設計とする）
- マップジオメトリ（PNTS, LINS, POLY, EPNT 等）の編集・変換

### 2.5. Directory Structure

[annealer](https://github.com/logue/annealer) のワークスペース構成を踏襲し、Rust クレートと TypeScript / Wasm バインディング・Web UI（Rstack / Web Components）を明確に分離する。

- **pnpm workspace**（`packages/*`, `apps/*`）と **Cargo workspace**（`crates/*`）の二層構成とする。
- ルートの `rstack.config.ts` はリポジトリ共通の `define.lint` / `define.fmt` / `define.staged` のみを持ち、各パッケージが自前の `rstack.config.ts`（ビルド・テスト）を持つ。
- `tsconfig.rstack.json` に共通コンパイラオプションを置き、各パッケージの `tsconfig.json` は用途別設定（`tsconfig.rslib.json`, `tsconfig.rstest.json` 等）を参照するだけにする。
- `PLAN.md` は設計とその根拠、`PROGRESS.md` は進捗を記録する。

```text
atque-rs/
├── Cargo.toml                    # Cargo workspace（members = ["crates/atque", "apps/desktop/src-tauri"], profile.wasm-release）
├── package.json                  # pnpm workspace ルート（private）
├── pnpm-workspace.yaml           # packages/*, apps/*
├── rstack.config.ts              # define.lint / define.fmt / define.staged のみ
├── tsconfig.rstack.json          # 共通コンパイラオプション
├── crates/
│   └── atque/                    # 単一クレート（crate-type = ["cdylib", "rlib"]）
│       ├── Cargo.toml            # features: default = ["cli"], cli, wasm
│       ├── src/
│       │   ├── lib.rs            # コア API（FS 非依存、&[u8] in/out）
│       │   ├── error.rs
│       │   ├── wad/              # WAD2 パーサー / シリアライザ
│       │   ├── macbinary/        # MacBinary II
│       │   ├── encoding/         # UTF-8 / MacJapanese / MacRoman
│       │   ├── resources/
│       │   │   ├── term.rs
│       │   │   ├── str_list.rs
│       │   │   ├── media.rs      # medi チャンク（Chisel ハック保護）
│       │   │   ├── pict.rs       # QuickDraw オペコードデコーダ
│       │   │   └── clut.rs
│       │   ├── wasm.rs           # #[cfg(feature = "wasm")] wasm-bindgen による同期 API
│       │   └── bin/
│       │       ├── atque.rs      # required-features = ["cli"]（clap）
│       │       └── atque/        # CLI 専用モジュール（ファイル入出力等）
│       └── tests/                # ラウンドトリップ等の結合テスト + fixtures/
├── packages/
│   ├── atque/                    # npm パッケージ `atque`: Wasm ラッパー（ESM, UMD）
│   │   ├── scripts/build-wasm.mjs
│   │   └── src/                  # index.ts, types/, wasm/（build:wasm の生成物）
│   └── terminal-viewer/          # Web Components `<marathon-terminal-viewer>`
│       └── fonts/                # AlephJPTerminal（源ノ等幅派生, WOFF2）+ OFL ライセンス文
├── apps/
│   ├── desktop/                  # Tauri デスクトップアプリ（crates/atque をコアとして利用）
│   ├── demo/                     # Playground（Durandal Terminal Browser, Rsbuild）
│   │                             #   → apps/docs/src/public/demo/ へ出力
│   └── docs/                     # ドキュメントサイト（Rspress, src は apps/docs/src/）
│                                 #   ADR は apps/docs/src/<lang>/guide/design/ に置く
│                                 #   → docs/ へ出力
└── scripts/                      # リポジトリ横断スクリプト（バージョン設定等）
```

| Path                       | Contents                                    | Tool      | Output                           |
| -------------------------- | ------------------------------------------- | --------- | -------------------------------- |
| `crates/atque`             | Rust コアとネイティブ `atque` CLI（`cli`）  | Cargo     | `target/`                        |
| `crates/atque`（`wasm`）   | Wasm バインディング                         | wasm-pack | `packages/atque/src/wasm/`       |
| `packages/atque`           | npm パッケージ `atque`（ライブラリ）        | Rslib     | `packages/atque/dist/`           |
| `packages/terminal-viewer` | Web Components `<marathon-terminal-viewer>` | Rslib     | `packages/terminal-viewer/dist/` |
| `apps/desktop`             | Tauri デスクトップアプリ                    | Tauri     | `target/`                        |
| `apps/demo`                | Playground（Durandal Terminal Browser）     | Rsbuild   | `apps/docs/src/public/demo/`     |
| `apps/docs`                | ドキュメントサイト                          | Rspress   | `docs/`                          |

- Wasm ビルドは annealer と同様に `wasm-pack build --features wasm --profile wasm-release` を `packages/atque/scripts/build-wasm.mjs` から実行する。

### 2.6. License Policy

上流 Atque は GPL-2.0 のため、コードを翻訳・移植すると派生物として GPL-2.0 が及ぶおそれがある。MIT を維持するため、以下を守る。

- 上流から取り込むのは**ファイルフォーマットの事実情報**（バイトレイアウト、フィールドの意味、定数値、オペコード番号）に限る。これらは ADR に自分の言葉で記述する。
- 実装は ADR を元に書き起こし、上流のソースコード・コメント・関数構成をそのまま Rust に置き換えない。
- 上流のソース片やテストデータをリポジトリにコピーしない（同梱ライブラリ EasyBMP 等も含む）。
- 依存クレートや外部データを取り込む場合は、出典とライセンスを ADR に記録する。GPL 系のものは採用しない。
- **フォールバック**: 用途が限られるため GPL でも支障はない。フルスクラッチが現実的でない箇所（上流コードの参照が不可欠な場合など）が出たときは、MIT に固執せず、上流 Atque に合わせてプロジェクト全体を **GPL-2.0** に切り替える選択肢を残す。
  - GPL-2.0 であれば、Atque が「GPL-2.0-only」でも「GPL-2.0 or later」でも Atque 由来のコードを取り込める。
  - 一方、GPL-2.0 と GPL-3.0 は非互換のため、Aleph One（GPL-3.0）のコードは取り込めない。Aleph One はデータ解釈の挙動を確認するための参照に留める。
- **上流ライセンス表記の不確かさ**: Aleph One は元々 GPL-2.0 で、のちに GPL-3.0 へ移行している。Atque は同じ作者によるもので、2014 年時点で UTF-8 ⇄ ASCII（MacRoman）変換など Aleph One 由来のコードを含んでいた。Atque の GPL-2.0 表記は Aleph One の GPL-3.0 移行時の変更漏れである可能性が高く、Atque のコードの実効ライセンスは GPL-3.0 かもしれない。
  - そのため「GPL-2.0 なら Atque のコードを安全に取り込める」とは言い切れない。現時点では Atque・Aleph One のどちらのコードも取り込まず、フルスクラッチを徹底する。
  - 特に文字コード変換は Aleph One 由来のコードが含まれる箇所のため、上流の実装を参照しない。独自の変換テーブルも持たず、既存のエンコーディングクレートに任せる（§3.2）。
  - フォールバックが必要になった時点で、上流の作者に Atque のライセンスの意図を確認してから GPL-2.0 / GPL-3.0 を決める。

## 3. ✅ Decision（Core Technical Specifications）

### 3.1. バイナリ解析と非破壊ラウンドトリップ（`wad/` & `resources/media.rs`）

- **リファレンス準拠**: [treellama/atque](https://codeberg.org/treellama/atque) の `ferro/` ディレクトリおよび `split.cpp` / `merge.cpp` が扱うバイナリレイアウトを互換性の基準とする（コードではなく仕様として参照する。§2.6）。
- **Chisel 複数液体ハックの保護**:
  - マップ内の `medi` チャンク（`media_definition`）に含まれる `texture`（`shape_descriptor` / `u16`）に対し、現在の環境テクスチャセットとの整合性チェックによるゼロクリア（サニタイズ）を行わない。
  - 分割時に抽出した生の `shape_descriptor` 値をそのまま保持し、結合時に無加工で書き戻す。
- **未知チャンクの保持**: コアが明示的にテキスト・画像変換を行わないマップジオメトリチャンク（PNTS, LINS, POLY, EPNT 等）は、生のバイトスライスとしてそのまま再結合する。

### 3.2. 文字コード戦略（`encoding/`）

- **正規エンコーディングは MacJapanese**: シナリオバイナリ（WAD / リソース）内のテキストの正は MacJapanese とする。
- **内部標準の UTF-8 化**: 分割出力されるテキストファイル（TERM、MML、STR#）および AI 翻訳パイプラインとの入出力はすべて UTF-8 に統一する（編集用の中間表現であり、バイナリへは MacJapanese に戻して書き込む）。
- **エンコーディング指定と自動判別**:

  | 操作  | オプション                                         | 挙動                                                                                                                                  |
  | ----- | -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
  | Split | `--encoding <auto\|utf8\|mac-japanese\|mac-roman>` | `auto`（既定）時は UTF-8 バリデーションを行い、不正なバイト列を含む場合は MacJapanese としてデコードする。MacRoman は明示指定時のみ。 |
  | Merge | `--target-encoding <mac-japanese\|mac-roman>`      | 既定は `mac-japanese`。既存エンジン互換の出力のみをサポートする。                                                                     |

- **変換は既存クレートに任せる**: 日本語改造版で独自テーブルをやめて libiconv に切り替えたのと同じ考え方で、`encoding/` は独自の変換テーブルを持たず、エンコーディングクレートの薄いラッパーとする。
  - 第一候補は `encoding_rs`（Pure Rust のため Wasm でも動作。Shift_JIS と MacRoman（`macintosh`）に対応）。
  - **選定条件**: Pure Rust であること（C ライブラリに依存すると `wasm` feature でビルドできない）、ライセンスが MIT と両立すること。GPL 系であれば別のクレートに変更する。
  - `encoding_rs` の Shift_JIS は WHATWG 仕様（Windows-31J 相当）のため、MacJapanese 固有の Apple 拡張文字は対応表どおりには変換されない可能性がある。ただし日本語シナリオでは丸数字（①）やローマ数字などの機種依存文字は使われておらず、実用上は JIS X 0208 の範囲に収まるため、特別な対応はしない。
  - 変換できない文字が現れた場合は、黙って置き換えずにエラーとして報告する（Merge 時に文字化けしたバイナリを出力しないため）。
- **UTF-8 出力は将来の拡張**: 次世代 Aleph One JP 向けに UTF-8 版シナリオの規格を作る可能性はあるが、現時点では実装しない。`--target-encoding` に値を追加するだけで対応できるよう、エンコーダは差し替え可能な設計にしておく。

### 3.3. PICT デコーダと全画面ターミナル再現（`resources/pict.rs`）

- **仮想スクリーン描画**: `picFrame` のバウンディングボックスで出力画像を切り抜かず、ターミナル全体の仮想キャンバス（640×480）を確保した上で、QuickDraw オペコード（`PackBitsRect`, `DirectBitsRect` 等）の `dstRect` 座標へクリッピングなしでピクセルを展開する。
- **安全性の担保**: 破損した `dstRect` 座標によるパニックを防ぐため、仮想キャンバス境界での安全なバウンダリチェックを実装する。

### 3.4. ターミナルテキストのフォント（`packages/terminal-viewer`）

Aleph One JP がゲーム内で使うフォントに合わせ、ターミナルテキストは**源ノ等幅（Source Han Mono）**で描画する。ゲーム内の見た目（文字幅・レイアウト）と一致させつつ、`$I`（イタリック）にも対応できる。

- **出典**: [logue/alephone `merge-upstream-2026` ブランチの `data/Japanese_Font/Subset Font/`](https://github.com/logue/alephone/tree/merge-upstream-2026/data/Japanese_Font/Subset%20Font)。Shift_JIS の範囲にサブセット化済み（1書体あたり約 1.7〜2.0 MB）。
- **書体の対応**（Aleph One JP のフォント ID 22 = 元の Courier に相当）:

  | ターミナルの書式   | 元のファイル                         | 改名後（予定）               |
  | ------------------ | ------------------------------------ | ---------------------------- |
  | 標準               | `SourceHanMono-Regular-subset.otf`   | `AlephJPTerminal-Regular`    |
  | `$B`（ボールド）   | `SourceHanMono-Bold-subset.otf`      | `AlephJPTerminal-Bold`       |
  | `$I`（イタリック） | `SourceHanMono-RegularIt-subset.otf` | `AlephJPTerminal-Italic`     |
  | `$B` + `$I`        | `SourceHanMono-BoldIt-subset.otf`    | `AlephJPTerminal-BoldItalic` |
  - 源ノ等幅には和文のイタリックがないため、Aleph One JP では FontForge で 15 度傾けたものを使っている。同じファイルを使うことで、ゲーム内のイタリック表示と一致する。

- **Web での配信**: OTF を WOFF2 に変換して `@font-face` で読み込む。4書体で合計 7 MB 程度になるため、`font-display: swap` と、使う書体だけを読み込む遅延ロードを検討する。Tauri 版も同じ CSS を使う。
- **改名（AlephJPTerminal）**: サブセット化・傾けたイタリックは OFL 上の改変版にあたり、予約フォント名 "Source" を使えない。AlephJPSansMono と同様に、フォント名を **AlephJPTerminal** に変更したものを使う。
  - ファイル名だけでなく、フォント内部の name テーブル（ファミリー名、フルネーム、PostScript 名など）も書き換える。
  - 改名は logue/alephone 側の `data/Japanese_Font/build_fonts.py` で行い、Aleph One JP の埋め込みフォントと atque-rs で同じファイルを共有する。
  - Aleph One JP はバイナリ埋め込みだが、OFL ではソフトウェアへの同梱も配布に含まれる。atque-rs の Web 版は WOFF2 をそのまま配信するため、改名は必須。
- **ライセンス**: 源ノ等幅は SIL Open Font License 1.1（予約フォント名 "Source"）。改変版も OFL 1.1 のまま配布する。MIT のプロジェクトに同梱してよいが、ライセンス文（Adobe の著作権表示を含む）を必ずフォントと一緒に配布する。フォントはコードではないため、§2.6 のフルスクラッチ方針の対象外。
- HUD 用の DotGothic16 やダイアログ用の AlephJPSansMono は、ターミナル表示では使わないため取り込まない。

## 4. 🛠️ Implementation Tasks

### Phase 1: 仕様抽出とプロジェクト基盤構築

- [ ] annealer の設定ファイル（`Cargo.toml`, `package.json`, `pnpm-workspace.yaml`, `rstack.config.ts`, `tsconfig.rstack.json`）をベースにリポジトリを初期化する。
- [ ] 現在の単一パッケージ構成（`src/`, `src-demo/`, `src-docs/`, `theme/`, `crates/atque-rs/`）を §2.5 の構成（`crates/*`, `packages/*`, `apps/*`）へ移行し、`AGENTS.md` の Project Structure / Commands を更新する。
- [ ] 最新 [treellama/atque](https://codeberg.org/treellama/atque)（`ferro/`, `split.cpp`, `merge.cpp`, `MacBinaryII.cpp`, `PICTResource.cpp`, `CLUTResource.cpp`, `ResourceManager.cpp`）から WAD2 / MacBinary / リソースフォーマットの仕様を抽出し、§2.6 に従って ADR として `apps/docs/src/<lang>/guide/design/` に整理する。

### Phase 2: コア & `cli` feature の実装（ラウンドトリップ検証）

- [ ] `wad` および `macbinary` パーサー・シリアライザを実装する。
- [ ] `term`, `str_list`, `media` の抽出・結合ロジックを実装する。
- [ ] **検証マイルストーン**: 英語版『Excalibur: Morgana's Revenge (EMR 3.0)』および『Marathon Rubicon』に対し split → 無変更 merge を実行し、複数液体（Chisel ハック）やゲーム進行が完全に維持されることを確認する。

### Phase 3: 日本語エンコーディング & AI 翻訳パイプライン統合

- [ ] エンコーディングクレートを選定し（ライセンスと Wasm 対応を確認）、MacJapanese / MacRoman ⇄ UTF-8 変換を実装する。
- [ ] EMR 3.0 等の実データで、テキストが MacJapanese の範囲に収まり、変換できない文字が出ないことを確認する。
- [ ] ターミナル制御タグ（`$B`, `$I`, `$C0`〜`$C7`, `#PICT` 等）の整合性検証バリデータを実装する。
- [ ] EMR 3.0 シナリオテキストの UTF-8 抽出と、AI 翻訳ワークフローでの実機テストを行う。

### Phase 4: `wasm` feature & Web 版 Durandal Terminal Browser

- [ ] `pict.rs`（QuickDraw オペコードデコーダ）および `clut.rs` を実装する。
- [ ] `wasm` feature（`src/wasm.rs`）による同期 Wasm API を公開し、`packages/atque` から npm パッケージとして提供する。
- [ ] logue/alephone の `build_fonts.py` に源ノ等幅サブセット4書体を AlephJPTerminal へ改名する処理を追加する（name テーブルの書き換えを含む）。
- [ ] AlephJPTerminal 4書体を WOFF2 に変換し、OFL のライセンス文と一緒に `packages/terminal-viewer/fonts/` に置く（§3.4）。
- [ ] Web Components（`<marathon-terminal-viewer>`）を実装する（実機準拠のレイヤー重ね合わせ描画、バイリンガル並列比較モード）。

### Phase 5: Tauri デスクトップアプリ

- [ ] `apps/desktop` に Tauri アプリを構築し、`crates/atque` のコア API を直接呼び出して split / merge を GUI で実行できるようにする。
- [ ] `<marathon-terminal-viewer>` を組み込み、分割結果のプレビューを表示する。

## 5. 📚 Finalization Checklist

- [ ] `PLAN.md` reflects latest agreed spec
- [ ] `docs/...` updated after finalization
- [ ] `README.md` updated after finalization
- [ ] Open questions are cleared

## 6. ❓ Open Questions

- [x] **予約フォント名 "Source" の扱い**: 改変版として AlephJPTerminal に改名する（§3.4）。
- [x] **Apple 拡張文字の扱い**: 日本語シナリオでは機種依存文字を使っていないため特別な対応はしない。変換できない文字はエラーとして報告する。
- [x] **ライセンス**: 現時点では MIT。フォールバック先は暫定で GPL-2.0。ただし Atque の GPL-2.0 表記は変更漏れの可能性があるため、フォールバック時に上流の作者へ確認する（§2.6）。
- [x] **Directory Structure**: annealer の構成を踏襲する（§2.5）。
- [x] **Lint / Format ツール**: annealer と同じく Rslint + Prettier（`rs lint` / `rs fmt`）とする。annealer でも oxlint / oxfmt は検討のうえ不採用。Rust 側は `clippy` / `rustfmt`。
- [x] **既存の `crates/atque-rs/`**: 空ディレクトリのため、`crates/atque` に置き換える。
- [x] **ADR の置き場所**: annealer に倣い `apps/docs/src/<lang>/guide/design/` に置く（`docs/` は Rspress のビルド出力先）。
- [x] **クレート分割**: annealer と同じく単一クレート `crates/atque` + feature（`cli` / `wasm`）とする。関心の分離はモジュール境界と feature gate で担保する。
- [x] **JS 版 CLI**: 作らない。代わりに Tauri デスクトップアプリ（`apps/desktop`）を用意する。
- [x] **`auto` 判別のフォールバック先**: 正は MacJapanese。UTF-8 として不正な場合は MacJapanese でデコードし、MacRoman は明示指定時のみ。UTF-8 版シナリオの規格は将来の拡張候補とし、現時点では実装しない。

---

## 🕒 Changelog

- 2026-12-13: Initial draft（Atque-rs 実装計画書を取り込み）
- 2026-12-13: Directory Structure を annealer 準拠に確定、Lint / Format を Rslint + Prettier に決定
- 2026-12-13: クレート構成を単一クレート `atque` + feature（`cli` / `wasm`）に決定
- 2026-12-13: ADR の置き場所、Tauri 採用（npm CLI は不採用）、正規エンコーディング MacJapanese を決定
- 2026-12-13: 上流を Codeberg に更新、ライセンス方針（MIT / フルスクラッチ）を追加
- 2026-12-13: 上流ライセンスを GPL-2.0 と明記、GPL-2.0 へのフォールバック方針を追加
- 2026-12-13: Aleph One（GPL-3.0）をランタイムの正とし、フォールバック先を GPL-3.0 に変更
- 2026-12-13: ライセンスを現時点 MIT に確定、フォールバック先を GPL-2.0 に変更
- 2026-12-13: Atque の GPL-2.0 表記が変更漏れである可能性と、文字コード変換を一次資料から作る方針を追記
- 2026-12-13: 文字コード変換を独自テーブルではなく既存クレート（第一候補 `encoding_rs`）で行う方針に変更
- 2026-12-13: Apple 拡張文字は特別扱いせず、変換できない文字はエラーとする方針に決定
- 2026-12-13: ターミナルテキストのフォントに源ノ等幅（Aleph One JP のサブセット）を採用
- 2026-12-13: ターミナル用フォントを AlephJPTerminal に改名する方針を追加
