# PROGRESS.md

Milestones and progress updates. The tasks of each phase are in `PLAN.md` §4.

## Phase 1: 仕様抽出とプロジェクト基盤構築

- [x] fullerene-tauri-starter ベースの構成へ移行（2026-12-30）
- [x] コアクレート `crates/atque` を追加（中身は未実装）
- [x] アプリのアイコンを差し替え（2026-12-31）
- [x] ファイルフォーマットの仕様を `app/docs/content/<lang>/design/` に整理し、実データで照合（2026-12-30）

## Phase 2: コア & `cli` feature の実装

- [x] WAD と MacBinary の読み書き（2026-12-30）
- [x] リソースフォークの読み書きと、WAD からのリソースの読み取り（2026-12-30）
- [x] Shift_JIS / Mac OS Roman と UTF-8 の変換（2026-12-31）
- [x] `STR#` と UTF-8 テキストの変換（2026-12-31）
- [x] `term` と `.term.txt` の変換（2026-12-31）
- [x] `medi` の種類の読み取り（2026-12-31。チャンクは加工しない）
- [x] コアの split / merge（2026-12-31）
- [x] CLI（2026-12-31）
- [x] 画像と PNG の変換、PNG の埋め込み（2026-12-31）
- [x] カラーテーブルとサウンドの変換、`.bmp` / `.jpg` の結合（2026-12-31）
- [x] 結合済みのシナリオのターミナルだけを差し替える API（2026-12-31。画面と CLI からは未使用）

## Phase 5: Tauri デスクトップアプリ

- [x] split / merge の Tauri コマンドと画面（2026-12-31）
- [x] 警告とエラーの日本語化（2026-12-31。CLI は英語のまま）

## Phase 3: 日本語エンコーディング & AI 翻訳パイプライン統合

- [x] ターミナルのリンター（2026-12-31）
- [x] 文字コードごとの違いを `encoding.rs` に集約し、Big5 等を追加できる形に整理（2026-12-31。Big5 自体は未対応）
- [x] MML のコメントによる文字コードの指定（2026-12-31）
