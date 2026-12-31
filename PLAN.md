# PLAN.md

> Working specification hub for AI discussions and implementation.

## 1. 🧾 Meta

- Project: Atque-rs（Atque の Rust 移植）
- Owner: Logue
- Updated: 2026-12-30
- Status: `Draft`

## 2. 💡 Draft Spec

### 2.1. Background

Marathon / Aleph One シナリオの分割・結合ユーティリティである [Atque](https://codeberg.org/treellama/atque)（2026年7月時点の C++17 / v2.0 ベース）と互換の機能を Rust でフルスクラッチ実装し、モダンなツールチェーンとして再構築する。

- **上流**: <https://codeberg.org/treellama/atque>（GitHub ミラー: <https://github.com/treellama/atque>。Copyright Gregory Smith、GPL-2.0）
- **ゲームランタイム**: [Aleph One](https://github.com/Aleph-One-Marathon/alephone)（GPL-3.0）。データの解釈（WAD の読み込み、ターミナル制御タグの扱い等）の正とする。
- **本プロジェクトのライセンス**: 現時点では MIT（上流のコードを移植・流用せず、フルスクラッチで実装するため）。詳細は §2.6 を参照。

### 2.2. Goal / Philosophy

- **関心の分離 (Separation of Concerns)**: バイナリ解析・変換のコアロジックと、入出力インターフェース（CLI / Wasm / Tauri デスクトップアプリ）を完全に分離する。コアは単一クレート `atque` とし、CLI と Wasm は Cargo feature（`cli` / `wasm`）で切り替える。Tauri アプリは別クレート `crates/app-core` とし、`atque` をライブラリとして呼び出す。コアモジュールは feature に依存しない（`clap` や `wasm-bindgen` を参照しない）。
- **非破壊ラウンドトリップ (Non-Destructive Roundtrip)**: Chisel 等による特殊ハック（複数液体メディアの `medi` チャンク等）をサニタイズで破壊せず、未変更チャンクおよび未知のディスクリプタを生バイト列のまま保持する。
- **マルチエンコーディング透過処理**: UTF-8 を標準の内部表現としつつ、従来の MacJapanese（Apple 拡張 Shift_JIS）および MacRoman との双方向変換・自動判別をコア層で完結させる。
- **Web ブラウザ完結動作 (Wasm First)**: ファイルシステムに依存しないインメモリ処理（`&[u8]` ⇄ 構造化データ / バイナリ）をコアの基本設計とし、ブラウザ版「Durandal Terminal Browser」や AI 翻訳パイプラインへそのまま組み込めるようにする。

### 2.3. Scope

- コア（`crates/atque` のライブラリ部分）: WAD2 / MacBinary / リソース（TERM, STR#, MML, `medi`, PICT, CLUT）の解析・シリアライズ、文字コード変換
- `cli` feature: ネイティブ `atque` コマンド（split / merge）
- `wasm` feature: 同期 Wasm API（`packages/atque` で TypeScript バインディングとして公開）
- Tauri デスクトップアプリ（`crates/app-core` + `app/ui`）: GUI での split / merge。npm パッケージ側には CLI を持たず、コマンドライン用途はネイティブ `atque` CLI、GUI 用途は Tauri が担う。
- Web Components `<marathon-terminal-viewer>`（Durandal Terminal Browser）

### 2.4. Out of scope

- npm パッケージ（`packages/atque`）での CLI 提供（annealer の `cli.ts` に相当するものは作らない）
- UTF-8 版シナリオバイナリの規格策定・出力（将来の拡張候補。コアの API はこれを阻害しない設計とする）
- マップジオメトリ（PNTS, LINS, POLY, EPNT 等）の編集・変換

### 2.5. Tech Stack & Directory Structure

[fullerene-tauri-starter](https://github.com/logue/fullerene-tauri-starter) をベースとする。スターター側の更新を取り込みやすいよう、ディレクトリ名とファイル名は変更しない（Tauri クレートのディレクトリは `app-core` のまま、パッケージ名だけ `atque-desktop` とする）。

#### 技術スタック

| 領域           | 採用技術                                                               |
| -------------- | ---------------------------------------------------------------------- |
| コア           | Rust 2024（`crates/atque`、FS 非依存、Wasm 対応）                      |
| デスクトップ   | Tauri v2（`crates/app-core`）、`thiserror`、`jiff`                     |
| フロントエンド | Vue 3、TypeScript 7、Carbon Web Components、Pinia、Vue I18n（en / ja） |
| ビルド・テスト | Rstack（Rsbuild / Rstest / Rspress、npm パッケージは Rslib）           |
| Lint / Format  | Oxlint + Oxfmt（`oxc.config.ts`）、Rust は `clippy` / `rustfmt`        |
| 型チェック     | vize（`.vue` を含む）+ `tsc`                                           |
| パッケージ管理 | pnpm workspace、Cargo workspace                                        |
| CI             | GitHub Actions（PR と `main` で Windows / Linux / macOS のテスト）     |
| リリース       | GitHub Actions（tauri-action）、Homebrew、Chocolatey                   |

#### 構成の方針

- **Cargo workspace**（`crates/*`）と **pnpm workspace**（`app/*`, `packages/*`）の二層構成とする。
- スターターにない Atque-rs 独自の部分は `crates/atque` と `packages/*` に置く。`packages/*` は npm で公開するもの、`app/*` は公開しないアプリとサイト。
- ルートの `rstack.config.ts` は `define.staged` のみを持ち、各パッケージが自前の `rstack.config.ts`（ビルド・テスト）を持つ。Lint / Format の設定はルートの `oxc.config.ts` に集約する。
- アプリ名・バージョン・URL は `app.env` を正とし、`pnpm --filter atque-ui sync:env` で `app/ui/package.json`、`crates/app-core/Cargo.toml`、`crates/app-core/tauri.conf.json` に反映する。`crates/atque` のバージョンはこれとは独立に管理する。
- アプリ名は `Atque-rs` とする。Tauri はアプリ名を実行ファイル名に使うため、`Atque` にすると、大文字と小文字を区別しないファイルシステムで CLI の `atque` と衝突する。
- `PLAN.md` は設計とその根拠、`PROGRESS.md` は進捗を記録する。

「（予定）」は、該当するフェーズで追加するもの。

```text
atque-rs/
├── app.env                       # アプリ名・バージョン・URL の正
├── Cargo.toml                    # Cargo workspace（members = ["crates/*"], profile.wasm-release）
├── package.json                  # pnpm workspace ルート（private）
├── pnpm-workspace.yaml           # app/*, packages/*
├── rstack.config.ts              # define.staged のみ
├── oxc.config.ts                 # Oxlint / Oxfmt
├── crates/
│   ├── atque/                    # コアクレート（crate-type = ["cdylib", "rlib"]）
│   │   ├── Cargo.toml            # features: default = ["cli"], cli, wasm（予定）
│   │   ├── src/
│   │   │   ├── lib.rs            # コア API（FS 非依存、&[u8] in/out）
│   │   │   ├── error.rs          # エラー型
│   │   │   ├── lint.rs           # ターミナルのリンター（結合とは独立）
│   │   │   ├── message.rs        # 警告とエラーの日本語訳
│   │   │   ├── bytes.rs          # 範囲検査付きの読み取り（内部用）
│   │   │   ├── wad.rs            # WAD2 パーサー / シリアライザ
│   │   │   ├── macbinary.rs      # MacBinary II
│   │   │   ├── media.rs          # `medi` の種類の読み取り（書き換えはしない）
│   │   │   ├── resource.rs       # リソースフォークと WAD 内のリソース
│   │   │   ├── scenario.rs       # 分割と結合（scenario/ に設定、レベル、リソースの処理、結合済みファイルのターミナル編集）
│   │   │   ├── str_list.rs       # `STR#` ⇄ UTF-8 テキスト
│   │   │   ├── terminal.rs       # `term` ⇄ `.term.txt`（terminal/ に書式、改行位置、プレビュー用データ）
│   │   │   ├── tag.rs            # 4 文字のタグ（内部用）
│   │   │   ├── encoding.rs       # Shift_JIS / MacRoman ⇄ UTF-8
│   │   │   ├── picture.rs        # `PICT` ⇄ PNG / JPEG、BMP の読み取り、`clut` ⇄ `.act`（内部用）
│   │   │   ├── sound.rs          # `snd ` ⇄ WAV（内部用）
│   │   │   ├── wasm.rs           # （予定）#[cfg(feature = "wasm")] wasm-bindgen による同期 API
│   │   │   └── bin/
│   │   │       └── atque/        # required-features = ["cli"]（clap）
│   │   │           ├── main.rs   # 引数と表示
│   │   │           └── files.rs  # ファイル入出力
│   │   └── tests/                # 結合テスト。実データは ATQUE_TEST_DATA で指定し、同梱しない
│   └── app-core/                 # Tauri アプリ（パッケージ名 atque-desktop）
│       ├── capabilities/         # Tauri の権限
│       ├── icons/
│       ├── src/                  # main.rs, command.rs, error.rs, logging.rs, lib.rs
│       └── tauri.conf.json
├── app/
│   ├── ui/                       # フロントエンド（Vue 3 + Carbon, Rsbuild）
│   │   └── src/                  # components/, composables/, locales/, plugins/, store/, styles/, types/
│   ├── docs/                     # ドキュメントサイト（Rspress）
│   │   └── content/{en,ja}/      # ADR は content/<lang>/design/ に置く
│   └── demo/                     # （予定）Durandal Terminal Browser（Web 版, Rsbuild）
├── packages/                     # （予定）
│   ├── atque/                    # npm パッケージ `atque`: Wasm ラッパー（ESM, UMD）
│   │   ├── scripts/build-wasm.mjs
│   │   └── src/                  # index.ts, types/, wasm/（build:wasm の生成物）
│   └── terminal-viewer/          # Web Components `<marathon-terminal-viewer>`
│       └── fonts/                # AlephJP Terminal Mono（源ノ等幅派生, WOFF2）+ OFL ライセンス文
├── scripts/                      # ビルド・リリース・バージョン同期・翻訳チェック
├── docker/                       # Linux / Windows 用ビルド環境
├── vcpkg/                        # C/C++ ライブラリ（現時点では使わない）
├── .choco/, .homebrew/           # 配布パッケージのテンプレート
└── .github/                      # docs.yml（Pages）, release.yml（v* タグ）
```

| Path                       | Contents                                    | Tool      | Output                           |
| -------------------------- | ------------------------------------------- | --------- | -------------------------------- |
| `crates/atque`             | Rust コアとネイティブ `atque` CLI（`cli`）  | Cargo     | `target/`                        |
| `crates/atque`（`wasm`）   | Wasm バインディング                         | wasm-pack | `packages/atque/src/wasm/`       |
| `crates/app-core`          | Tauri デスクトップアプリ                    | Tauri     | `target/`                        |
| `app/ui`                   | デスクトップアプリの画面                    | Rsbuild   | `app/ui/dist/`                   |
| `app/docs`                 | ドキュメントサイト                          | Rspress   | `app/docs/dist/`                 |
| `app/demo`                 | Durandal Terminal Browser（Web 版）         | Rsbuild   | `app/docs/content/public/demo/`  |
| `packages/atque`           | npm パッケージ `atque`（ライブラリ）        | Rslib     | `packages/atque/dist/`           |
| `packages/terminal-viewer` | Web Components `<marathon-terminal-viewer>` | Rslib     | `packages/terminal-viewer/dist/` |

- Wasm ビルドは `wasm-pack build --features wasm --profile wasm-release` を `packages/atque/scripts/build-wasm.mjs` から実行する。
- `<marathon-terminal-viewer>` はフレームワークに依存しない Web Components とし、`app/ui`（Vue）と `app/demo` の両方から同じものを使う。

### 2.6. License Policy

上流 Atque は GPL-2.0 のため、コードを翻訳・移植すると派生物として GPL-2.0 が及ぶおそれがある。MIT を維持するため、以下を守る。

- 上流から取り込むのは**ファイルフォーマットの事実情報**（バイトレイアウト、フィールドの意味、定数値、オペコード番号）に限る。これらは ADR に自分の言葉で記述する。
- 実装は ADR を元に書き起こし、上流のソースコード・コメント・関数構成をそのまま Rust に置き換えない。
- 上流のソース片やテストデータをリポジトリにコピーしない（同梱ライブラリ EasyBMP 等も含む）。
- 依存クレートや外部データを取り込む場合は、出典とライセンスを ADR に記録する。GPL 系のものは採用しない。
- **フォールバック**: 用途が限られるため GPL でも支障はない。フルスクラッチが現実的でない箇所（上流コードの参照が不可欠な場合など）が出たときは、MIT に固執せず、上流 Atque に合わせてプロジェクト全体を **GPL-2.0** に切り替える選択肢を残す。
  - GPL-2.0 であれば、Atque が「GPL-2.0-only」でも「GPL-2.0 or later」でも Atque 由来のコードを取り込める。
  - 一方、GPL-2.0 と GPL-3.0 は非互換のため、Aleph One（GPL-3.0）のコードは取り込めない。Aleph One はデータ解釈の挙動を確認するための参照に留める。
- **上流のライセンス表記**（2026-12-30 確認、`2f5927f`）: Atque のソースファイルの多くは、ヘッダーに「GPL version 2, or (at your option) any later version」と明記している。`COPYING.txt` は GPL-2.0 の本文だが、GPL-2.0-only ではない。
  - したがって、これらのファイルは GPL-3.0 のプロジェクトにも取り込める。フォールバック先を GPL-3.0 にすれば、Atque と Aleph One の両方を参照できる可能性がある。
  - ただし `atque.cpp`、`ferro/AStream.*`（Aleph One から派生と記載）、同梱の EasyBMP にはこのヘッダーがない。取り込む場合はファイルごとに確認する。
  - 現時点では、どちらのコードも取り込まず、フルスクラッチを徹底する。
  - 文字コード変換は独自の変換テーブルを持たず、既存のエンコーディングクレートに任せる（§3.2）。

## 3. ✅ Decision（Core Technical Specifications）

### 3.1. バイナリ解析と非破壊ラウンドトリップ（`wad.rs` & `media.rs`）

- **リファレンス準拠**: [treellama/atque](https://codeberg.org/treellama/atque) の `ferro/` ディレクトリおよび `split.cpp` / `merge.cpp` が扱うバイナリレイアウトを互換性の基準とする（コードではなく仕様として参照する。§2.6）。
- **複数液体の保護**:
  - 1 つのマップに、環境テクスチャセットと異なるものも含めて複数種類の液体を置いたシナリオがある。RubiconX ではレベル 19 と 64 に溶岩とグーが混在する。初期の日本語版（2007 年頃）では、これらの片方が消える問題を解決できず、マップに日本語を手作業で流し込んでいた。
  - 種類（`medi` のオフセット 0）を環境と照合して液体を消したり書き換えたりせず、`medi` チャンク全体を無加工で書き戻す。
  - 2026-12-30 の確認で、実データの `texture` はすべて `0xFFFF` で、Aleph One が実行時に種類から決めていることが分かった。当初の「`texture`（`shape_descriptor`）を保護すればよい」という理解は誤り。
- **未知チャンクの保持**: コアが明示的にテキスト・画像変換を行わないマップジオメトリチャンク（PNTS, LINS, POLY, EPNT 等）は、生のバイトスライスとしてそのまま再結合する。

### 3.2. 文字コード戦略（`encoding.rs`）

- **正規エンコーディングは MacJapanese**: シナリオバイナリ（WAD / リソース）内のテキストの正は MacJapanese とする。
- **内部標準の UTF-8 化**: 分割出力されるテキストファイル（TERM、MML、STR#）および AI 翻訳パイプラインとの入出力はすべて UTF-8 に統一する（編集用の中間表現であり、バイナリへは MacJapanese に戻して書き込む）。
- **エンコーディング指定と自動判別**:

  | 操作  | オプション                                       | 挙動                                                                                                                                |
  | ----- | ------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------- |
  | Split | `--encoding <auto\|shift-jis\|mac-roman\|utf-8>` | `auto`（既定）時は UTF-8 バリデーションを行い、不正なバイト列を含む場合は Shift_JIS としてデコードする。MacRoman は明示指定時のみ。 |
  | Merge | `--target-encoding <shift-jis\|mac-roman>`       | 既定は `atque.toml` の値、なければ `shift-jis`。既存エンジン互換の出力のみをサポートする。                                          |

- **変換は既存クレートに任せる**: 日本語改造版で独自テーブルをやめて libiconv に切り替えたのと同じ考え方で、`encoding.rs` は独自の変換テーブルを持たず、エンコーディングクレートの薄いラッパーとする。
  - `encoding_rs` を採用する（Pure Rust のため Wasm でも動作。Shift_JIS と MacRoman（`macintosh`）に対応）。
  - **選定条件**: Pure Rust であること（C ライブラリに依存すると `wasm` feature でビルドできない）、ライセンスが MIT と両立すること。GPL 系であれば別のクレートに変更する。
  - `encoding_rs` のライセンスは「(Apache-2.0 OR MIT) AND BSD-3-Clause」で、MIT と両立する。
  - `encoding_rs` の Shift_JIS は WHATWG 仕様（Windows-31J 相当）で、NEC・IBM の拡張文字を含む。当初は「機種依存文字は使われていない」と想定していたが、RubiconX 日本語版は、文字化けの演出に `㍻` や `㌘` などを使っている。Windows の Shift_JIS（CP932）の範囲には収まるが、JIS X 0208 には含まれない。
  - 日本語版の M1A1 と RubiconX のターミナル計 406 件で、デコードして再エンコードした結果が元のバイト列とすべて一致することを確認した（2026-12-30）。RubiconX 日本語版の 2019 年版は、Atque の日本語改造版（Atque-JP）で分割・結合されたもの。MacJapanese 固有の Apple 拡張文字への特別な対応はしない。
  - Apple の Shift_JIS 固有の 1 バイト文字（`0x80`、`0xA0`、`0xFD`〜`0xFF`）は、M1A1 日本語版のゲーム本体（`Marathon.appl`）の `STR#` に 2 か所ある（`™` と `…`）。シナリオのファイルにはないため、エラーのままとする。
  - 自動判別は、シナリオ内のすべてのテキストをまとめて行う。半角カナの「ﾃｽ」のように、短い Shift_JIS のテキストは UTF-8 としても正しいことがあるため。
  - 同じ JIS の文字が macOS と Windows で異なる Unicode になるもの（`〜` と `～`、`—` と `―` など 6 組）は、結合時にどちらも受け付ける。macOS の日本語入力は Windows と異なる側を出力するため。
  - 変換できない文字が現れた場合は、黙って置き換えずにエラーとして報告する（Merge 時に文字化けしたバイナリを出力しないため）。
- **UTF-8 出力は将来の拡張**: Aleph One JP 本体の UTF-8 への移行が検討されているが、現時点では実装しない。`--target-encoding` に値を追加するだけで対応できるよう、エンコーダは差し替え可能な設計にしておく。移行時には、次の点を本体側と合わせて決める。
  - `STR#` の 1 文字列は最大 255 バイトのため、全角文字は Shift_JIS の 127 文字から UTF-8 では 85 文字に減る。
  - バイナリにはエンコーディングを示す情報がないため、エンジンが判別する方法が必要になる。

### 3.3. PICT デコーダと全画面ターミナル再現（`picture/pict.rs`）

- **分割時の変換**: 枠いっぱいの単一ビットマップだけを PNG にする。それ以外（複数の部品、描画命令、拡大縮小、JPEG など）は、PNG にすると情報が失われるため `.pct` のまま残し、警告する。
- **仮想スクリーン描画**（ターミナルビューア用、未実装）: `picFrame` のバウンディングボックスで出力画像を切り抜かず、ターミナル全体の仮想キャンバス（640×480）を確保した上で、QuickDraw オペコード（`PackBitsRect`, `DirectBitsRect` 等）の `dstRect` 座標へクリッピングなしでピクセルを展開する。
- **安全性の担保**: 破損した `dstRect` 座標によるパニックを防ぐため、仮想キャンバス境界での安全なバウンダリチェックを実装する。

### 3.4. ターミナルテキストのフォント（`packages/terminal-viewer`）

Aleph One JP がゲーム内で使うフォントに合わせ、ターミナルテキストは**源ノ等幅（Source Han Mono）**で描画する。ゲーム内の見た目（文字幅・レイアウト）と一致させつつ、`$I`（イタリック）にも対応できる。

- **文字幅**: 源ノ等幅の半角は 2/3 em で、全角の半分ではない（全角 2 文字と半角 3 文字が同じ幅。実測では、12 ポイントで半角 8、全角 12 ピクセル）。英語版の Courier Prime も 0.6 em で、半角 1/2 em のフォントを使うとアスキーアートが横に潰れる。代替フォントにも 1/2 em のものを使わない。
- **行数**: `term` の行数は、この幅で数える。1 バイト 7 ピクセルという数え方は保存値と最もよく一致するが、分割・結合ツールの数え方であり、ゲームの描画とは異なる。
- **オリジナル版**: 英語版は Courier、日本語版は Osaka（プロポーショナル）で表示していた。ビューアは Aleph One JP に合わせ、Osaka での表示は再現しない。

- **出典**: [logue/alephone `merge-upstream-2026` ブランチの `data/Japanese_Font/Subset Font/`](https://github.com/logue/alephone/tree/merge-upstream-2026/data/Japanese_Font/Subset%20Font)。Shift_JIS の範囲にサブセット化済み（1書体あたり約 1.7〜2.0 MB）。
- **書体の対応**（Aleph One JP のフォント ID 22 = 元の Courier に相当）:

  | ターミナルの書式   | 元のファイル                         | 改名後                          |
  | ------------------ | ------------------------------------ | ------------------------------- |
  | 標準               | `SourceHanMono-Regular-subset.otf`   | `AlephJPTerminalMono-Regular`   |
  | `$B`（ボールド）   | `SourceHanMono-Bold-subset.otf`      | `AlephJPTerminalMono-Bold`      |
  | `$I`（イタリック） | `SourceHanMono-RegularIt-subset.otf` | `AlephJPTerminalMono-RegularIt` |
  | `$B` + `$I`        | `SourceHanMono-BoldIt-subset.otf`    | `AlephJPTerminalMono-BoldIt`    |
  - 源ノ等幅には和文のイタリックがないため、Aleph One JP では FontForge で 15 度傾けたものを使っている。同じファイルを使うことで、ゲーム内のイタリック表示と一致する。

- **Web での配信**: OTF を WOFF2 に変換して `@font-face` で読み込む。4書体で合計 7 MB 程度になるため、`font-display: swap` と、使う書体だけを読み込む遅延ロードを検討する。Tauri 版も同じ CSS を使う。
- **改名（AlephJP Terminal Mono）**: サブセット化・傾けたイタリックは OFL 上の改変版にあたり、予約フォント名 "Source" を使えない。AlephJPSansMono と同様に、フォント名を **AlephJP Terminal Mono** に変更したものを使う。
  - ファイル名だけでなく、フォント内部の name テーブル（ファミリー名、フルネーム、PostScript 名など）も書き換える。
  - 改名は logue/alephone 側の `data/Japanese_Font/build_fonts.py` で行い、Aleph One JP の埋め込みフォントと atque-rs で同じファイルを共有する。
  - Aleph One JP はバイナリ埋め込みだが、OFL ではソフトウェアへの同梱も配布に含まれる。atque-rs の Web 版は WOFF2 をそのまま配信するため、改名は必須。
- **ライセンス**: 源ノ等幅は SIL Open Font License 1.1（予約フォント名 "Source"）。改変版も OFL 1.1 のまま配布する。MIT のプロジェクトに同梱してよいが、ライセンス文（Adobe の著作権表示を含む）を必ずフォントと一緒に配布する。フォントはコードではないため、§2.6 のフルスクラッチ方針の対象外。
- HUD 用の DotGothic16 やダイアログ用の AlephJPSansMono は、ターミナル表示では使わないため取り込まない。

## 4. 🛠️ Implementation Tasks

### Phase 1: 仕様抽出とプロジェクト基盤構築

- [x] fullerene-tauri-starter をベースに、リポジトリを §2.5 の構成（`crates/*`, `app/*`）へ移行し、`AGENTS.md` と `README.md` を更新する。
- [x] コアクレート `crates/atque` を追加し、`crates/app-core` から参照する。
- [x] アプリのアイコンをスターターのものから差し替える。
- [x] 最新 [treellama/atque](https://codeberg.org/treellama/atque)（`ferro/`, `split.cpp`, `merge.cpp`, `MacBinaryII.cpp`, `PICTResource.cpp`, `CLUTResource.cpp`, `ResourceManager.cpp`）から WAD2 / MacBinary / リソースフォーマットの仕様を抽出し、§2.6 に従って ADR として `app/docs/content/<lang>/design/` に整理する。

### Phase 2: コア & `cli` feature の実装（ラウンドトリップ検証）

- [x] `wad` および `macbinary` パーサー・シリアライザを実装する。
- [x] リソースフォークのパーサー・シリアライザと、WAD からのリソースの読み取りを実装する。
- [x] `str_list`（`STR#`）と UTF-8 テキストの変換を実装する。
- [x] `terminal`（`term`）とテキストの変換を実装する。
- [x] `media`（`medi`）の種類の読み取りを実装する。分割・結合ではチャンクを加工しない。
- [x] フォルダーへの分割と、フォルダーからの結合（split / merge）をコアに実装する。
- [x] `atque` コマンド（CLI）を実装する。
- [x] 画像の変換を実装する。8 ビットの `PICT` は `clut` と組にして 8 ビット PNG、それ以外はフルカラー PNG で入出力する。Cinemascope の画像（枠 307、画素 614）は番号を `atque.toml` に記録し、編集後も枠を保つ。
- [x] 結合時の画像の保存方法を選べるようにする（`--pictures legacy|embed`）。
- [x] 元の Atque のフォルダーにある `.bmp` / `.jpg` を結合できるようにする。
- [x] カラーテーブル（`.act`）とサウンド（`.wav`）の変換を実装する。
- [ ] **検証マイルストーン**: 英語版『Excalibur: Morgana's Revenge (EMR 3.0)』および『Marathon Rubicon』に対し split → 無変更 merge を実行し、複数液体（Chisel ハック）やゲーム進行が完全に維持されることを確認する。

### Phase 3: 日本語エンコーディング & AI 翻訳パイプライン統合

- [x] エンコーディングクレートを選定する（`encoding_rs`）。
- [x] MacJapanese / MacRoman ⇄ UTF-8 変換を実装する。
- [ ] EMR 3.0 等の実データで、テキストが MacJapanese の範囲に収まり、変換できない文字が出ないことを確認する。
- [x] ターミナル制御タグ（`$B`, `$I`, `$C0`〜`$C7`, `#PICT` 等）の整合性検証を、結合から独立したリンター（`atque::lint`、`atque lint`、アプリの「ターミナルの検査」）として実装する。
- [ ] （将来）中国語シナリオのために Big5 等を追加する。
  - `TextEncoding` に値を足し、`encoding.rs` の `match` を埋める（文字の長さ、描画幅、文字化けの対応）。続けて `settings.rs` の名前、CLI と `crates/app-core` の選択肢、画面の一覧に加える。
  - 前提（ASCII がそのままで、ほかの文字に 0x40 未満のバイトがない）は Big5 と GBK が満たす。GB18030 は 4 バイト文字に数字のバイトを含むため満たさない。
  - Shift_JIS と Big5 は確実には見分けられないため、自動判別には含めない。シナリオ全体の MML（テキストリソース 128 番）に `<!-- Encode: Big5 -->` のようなコメントを入れて指定する。コメントなので、ゲーム本体には影響しない。読み取りは実装済みで、`TextEncoding::declared` に名前を足せばよい。
  - 表示できるかはゲーム側次第。Aleph One 側の対応と、代わりに UTF-8 を使う案を先に検討する。
- [ ] EMR 3.0 シナリオテキストの UTF-8 抽出と、AI 翻訳ワークフローでの実機テストを行う。

### Phase 4: `wasm` feature & Web 版 Durandal Terminal Browser

- [x] `picture/pict.rs`（単一ビットマップの `PICT` と `clut` の読み書き）を実装する。
- [x] ターミナルエディタ用の API（`scenario::ScenarioFile`、`lint::check_text`）を実装する。結合済みのシナリオを開き、分割フォルダーを経由せずにターミナルだけを差し替える。
  - 編集したレベルの `term` と WAD のチェックサム、位置情報だけが変わる。MacBinary のほかのヘッダー、リソースフォーク、ほかのチャンクは元のバイト列を保つ。
  - 編集後も開いた時点の `term` と比べるため、テキストを元に戻せばバイト列も元に戻る。
- [x] プレビュー用に、ターミナルのグループ、書式、改行位置を構造化データで返す API（`terminal::layout`）と、`#PICT` の画像を番号で取り出す API（`ScenarioFile::picture`）を実装する。
  - 画像は Aleph One と同じ順で探す。番号に 20000、10000 を足した高色数版、元の番号の順で、それぞれリソースフォーク、WAD の順に見る。レベルと同じ番号の画像も取り出せる。
  - 描画命令や複数の部品でできた `PICT` には未対応（§3.3）。
- [ ] `wasm` feature（`src/wasm.rs`）による同期 Wasm API を公開し、`packages/atque` から npm パッケージとして提供する。
- [x] logue/alephone の `build_fonts.py` に源ノ等幅サブセット4書体を AlephJP Terminal Mono へ改名する処理を追加する（name テーブルの書き換えを含む）。
- [x] AlephJP Terminal Mono 4書体を WOFF2 に変換し、OFL のライセンス文と一緒に `app/ui/src/assets/fonts/` に置く（§3.4）。使うのはターミナルのプレビューだけ。
- [ ] `packages/terminal-viewer` の作成時に、同じフォントを `packages/terminal-viewer/fonts/` でも使えるようにする。
- [ ] Web Components（`<marathon-terminal-viewer>`）を実装する（実機準拠のレイヤー重ね合わせ描画、バイリンガル並列比較モード）。

### Phase 5: Tauri デスクトップアプリ

- [x] `crates/app-core` に split / merge の Tauri コマンドを追加し、`crates/atque` のコア API を直接呼び出す。
- [x] `app/ui` のサンプル画面（`MainContent.vue` と `echo_message` / `process_data` コマンド）を、split / merge の画面に置き換える。
- [x] ターミナルの編集画面（`EditPanel.vue`、`TerminalPreview.vue`）を追加する。開いたシナリオはバックエンドが保持し、画面はレベルごとのテキストだけを持つ。
  - 入力欄（`TerminalEditor.vue`）は `vue-codemirror6`、配色は `@c60/codemirror-theme` を使う。構文の色分け（`terminalLanguage.ts`）は表示だけに使い、間違いの判定は `crates/atque` の検査に任せる。
  - プレビューは SVG で描く。1 文字ずつ位置を指定するため、フォントが違ってもゲームと同じ文字幅で並ぶ。
  - 文字色は設定画面で選ぶ（Marathon、RubiconX、カスタム）。MML の読み込みは、今の色を上書きしてカスタムに保存する（`terminal::override_colors`）。設定はアプリの設定フォルダーの `settings.toml` に保存する。
- [ ] `<marathon-terminal-viewer>` ができたら、`TerminalPreview.vue` を置き換える。

## 5. 📚 Finalization Checklist

- [ ] `PLAN.md` reflects latest agreed spec
- [ ] `docs/...` updated after finalization
- [ ] `README.md` updated after finalization
- [ ] Open questions are cleared

## 6. ❓ Open Questions

- [x] **予約フォント名 "Source" の扱い**: 改変版として AlephJP Terminal Mono に改名する（§3.4）。
- [x] **Apple 拡張文字の扱い**: `encoding_rs` が扱う範囲で足りるため、特別な対応はしない。変換できない文字はエラーとして報告する。
- [x] **ライセンス**: 現時点では MIT。フォールバック先は暫定で GPL-2.0。Atque は GPL-2.0-or-later と確認できたため、GPL-3.0 も選べる（§2.6）。
- [x] **Directory Structure / 技術スタック**: fullerene-tauri-starter をベースとする（§2.5）。annealer 準拠の案は取りやめ。
- [x] **Lint / Format ツール**: スターターに合わせて Oxlint + Oxfmt とする（以前の Rslint + Prettier 案から変更）。Rust 側は `clippy` / `rustfmt`。
- [x] **既存の `crates/atque-rs/`**: 空ディレクトリのため、`crates/atque` に置き換える。
- [x] **ADR の置き場所**: `app/docs/content/<lang>/design/` に置く。
- [x] **クレート分割**: コアは単一クレート `crates/atque` + feature（`cli` / `wasm`）とし、Tauri アプリのみ `crates/app-core` に分ける。関心の分離はモジュール境界と feature gate で担保する。
- [x] **JS 版 CLI**: 作らない。代わりに Tauri デスクトップアプリ（`crates/app-core` + `app/ui`）を用意する。
- [x] **`auto` 判別のフォールバック先**: 正は MacJapanese。UTF-8 として不正な場合は MacJapanese でデコードし、MacRoman は明示指定時のみ。UTF-8 版シナリオの規格は将来の拡張候補とし、現時点では実装しない。
- [x] **ターミナルのラウンドトリップ**: `.term.txt` だけでは元の `term` チャンクと同じバイト列に戻らない。元のチャンクを `.sceA` に残し、テキストに変更がないターミナルは元のバイト列を使う。変更があるものだけを、テキストから作り直す。
- [x] **`STR#` のテキスト形式**: UTF-8 テキスト（`.txt`）で書き出す。1 行に 1 文字列とし、文字列内の改行とバックスラッシュは `\r`、`\n`、`\\` と書く。元の Atque は `.bin` で書き出すため、このテキストは元の Atque では結合できない。UTF-8 にするのは書き出したテキストだけで、シナリオファイルの内部は当面 Shift_JIS のままとし、結合時に変換する。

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
- 2026-12-30: 技術スタックとディレクトリ構成を fullerene-tauri-starter ベースに変更（Vue 3 + Carbon の UI、Oxlint + Oxfmt）。リポジトリの移行を実施
- 2026-12-30: ファイルフォーマットの仕様を `app/docs/content/<lang>/design/` に整理。上流が GPL-2.0-or-later であることを確認し、`encoding_rs` を採用
- 2026-12-30: `wad` と `macbinary` を実装。日本語版の M1A1 と RubiconX の WAD 6 ファイルが、読み書き後もバイト単位で一致することを確認
- 2026-12-30: `resource` を実装。Images ファイルは、リソースフォークと WAD（Windows 95 形式）のどちらでも同じリソースとして読める
- 2026-12-31: `STR#` を UTF-8 テキストで書き出すことに決定。Aleph One JP 本体の UTF-8 移行に備えた検討事項を追加
- 2026-12-31: `encoding` を実装。ターミナルの影文字・袋文字は `finf` リソースの基準スタイルによる可能性が高いことを確認
- 2026-12-31: ターミナルの行数を、1 バイト 7 ピクセルではなくゲームのフォントの幅（半角 8、全角 12 ピクセル）で数える方針に変更
- 2026-12-31: `str_list` を実装。変換できない `STR#` は、分割時に `.bin` のまま書き出して知らせる
- 2026-12-31: `terminal` を実装。1 人プレイでは Aleph One が行数を計算し直し、保存値はネットワークプレイでだけ使うことを確認
- 2026-12-31: `media` を実装。`medi` は読み取り専用とし、分割・結合では加工しない
- 2026-12-31: `scenario`（split / merge）を実装。元の配置で表せない情報は `atque.toml` に記録する。分割と結合の後、M1A1 のマップと、M1A1・RubiconX の Images がバイト単位で一致し、RubiconX のマップは途中で切れたレベル名の 1 バイトを除いて内容が一致することを確認
- 2026-12-31: 画像を PNG（8 ビットはインデックスカラー）で入出力する方針に決定
- 2026-12-31: `atque` コマンドを実装。分割先は空のフォルダーに限り、結合先の上書きには `--force` を必要とする。値の名前は `atque.toml` に合わせて `shift-jis` とし、`mac-japanese` も受け付ける
- 2026-12-31: `picture` を実装。PNG の読み書きには `png` クレート（MIT OR Apache-2.0、Pure Rust）を採用。M1A1 と RubiconX の `PICT` 329 件がすべて PNG に変換でき、元の `PICT` を使わずに作り直しても画素が一致することを確認
- 2026-12-31: 結合時に PNG を埋め込むモードを追加。Aleph One（1.12b1、JP の `merge-upstream-2026`）は `PICT` に直接入れた PNG を読めないため、JPEG 用の QuickTime 画像（`0x8200`）に PNG を入れる。エンジンがコーデック名 `jpeg` しか受け付けず、中身の形式は SDL_image が判別することを利用している。Aleph One JP が PNG を直接読めるようになれば、より単純な形式に変えられる
- 2026-12-31: `.act`、`.wav`、`.bmp`、`.jpg` の変換を実装。元のバイト列に戻せないカラーテーブル（ゲーム本体のものなど）は `.bin` のまま残す
- 2026-12-31: 分割時のレベルのフォルダー名を、レベル選択画面での名前（WAD のディレクトリ）から実際のレベル名（`Minf`）に変更。レベル選択画面での名前は `Level Select Names.txt` だけに書く
- 2026-12-31: RubiconX の 614×266 の画像 11 件は、`PICT` の枠も 614 のため Aleph One で縮小される（実機で確認）。2019 年の JP 版も枠が 307 の場合だけ全幅で描画する。元の Atque は枠の異なる画像を変換せずに残すため、枠は画像を日本語版に差し替えたときに失われた可能性が高い。プレビューでは枠に関係なく全幅で表示し、枠がないことを知らせる
- 2026-12-31: `CENTER` のない `#PICT` が参照する幅 614 の `PICT` には、結合時と編集画面での保存時に、枠 307 を自動で付ける方針に変更（ユーザーの決定）。「変更のないチャンクはバイト単位で維持する」原則の例外で、変わるのはヘッダーの枠の幅だけ。JPEG は対象外
- 2026-12-31: プレビューの文字色を、`Scripts` フォルダーの MML の自動読み取りから、設定画面での選択に変更。初期値は Marathon の色
