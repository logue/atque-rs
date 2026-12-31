<figure align="center">

![logo](./crates/app-core/icons/Square284x284Logo.png)

</figure>

# Atque-rs

Splits and merges [Marathon](https://alephone.lhowon.org/) / Aleph One scenarios. It is a Rust port of [Atque](https://codeberg.org/treellama/atque), written from scratch.

> [!NOTE]
> Atque-rs is at an early stage: merged scenarios have had little testing in the game, so keep a copy of the original. See [PLAN.md](PLAN.md) for the design and the roadmap (in Japanese).

## Tech Stack

- **Core**: Rust, usable from the desktop app, a native CLI and WebAssembly
- **Desktop app**: Tauri v2
- **Frontend**: Vue 3, TypeScript, Carbon Web Components, Pinia, Vue I18n
- **Tooling**: pnpm, Rstack (Rsbuild, Rstest, Rspress), Oxlint, Oxfmt

The layout is based on [fullerene-tauri-starter](https://github.com/logue/fullerene-tauri-starter).

## Usage

Download the desktop app from the [releases page](https://github.com/logue/atque-rs/releases). The `atque` command has to be built from this repository:

```bash
cargo install --path crates/atque
atque split "Map.sceA" "Map"           # Make a folder of editable files
atque lint "Map"                       # Find mistakes in the terminals
atque merge "Map" "New Map.sceA"       # Make a scenario from the folder
```

See [Command Line](app/docs/content/en/command-line.md) for details. The [desktop app](app/docs/content/en/desktop-app.md) does the same with a screen, and also edits terminals without a split.

## Development

### Prerequisites

- Node.js >= 24
- pnpm >= 12.19
- Rust >= 1.100.1
- [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS

### Commands

```bash
pnpm install           # Install dependencies and set up the Git hooks
pnpm run dev:tauri     # Run the desktop app
pnpm run dev           # Run the frontend only, in the browser
pnpm run build:tauri   # Build the desktop app
pnpm run dev:docs      # Run the documentation site
```

### Checks

```bash
pnpm run check         # Lint and format check (Oxlint, Oxfmt)
pnpm run type-check    # Type check, including .vue files (vize)
pnpm run test          # Unit tests (Rstest)
cargo clippy           # Lint the Rust code
cargo test             # Rust tests
```

## Project Structure

```
.
├─ crates/          # Rust crates (Cargo workspace)
│  ├─ atque/        # Core library: splits and merges scenarios
│  └─ app-core/     # Tauri application
├─ app/             # User-facing packages (pnpm workspace)
│  ├─ ui/           # Frontend (Vue 3 + Carbon + Rstack)
│  └─ docs/         # Documentation site (Rspress)
├─ scripts/         # Build, release and version scripts
├─ docker/          # Dockerfiles for reproducible builds
├─ vcpkg/           # C/C++ libraries to install with vcpkg (none for now)
└─ app.env          # App name, version and URLs
```

The name, version and URLs of the app come from `app.env`. After editing it, run `pnpm --filter atque-ui sync:env`.

## License

©2026 by Logue. Licensed under the [MIT License](LICENSE).

The AlephJP Terminal Mono fonts in `app/ui/src/assets/fonts/` are a modified version of Source Han Mono, under the [SIL Open Font License 1.1](app/ui/src/assets/fonts/OFL.txt).

[![GitHub Sponsors](https://img.shields.io/github/sponsors/logue?label=Sponsor&logo=github&color=ea4aaa)](https://github.com/sponsors/logue)
