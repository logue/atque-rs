# Atque-rs — AI Agent Instructions

## Architecture

**Tauri v2 desktop app** — Vue 3 (TypeScript) frontend + Rust backend, pnpm monorepo.

| Layer     | Location               | Key Tech                                                 |
| --------- | ---------------------- | -------------------------------------------------------- |
| Frontend  | `app/ui/src/`          | Vue 3, Carbon Web Components, Rstack, Pinia, vue-i18n 11 |
| Core      | `crates/atque/src/`    | Rust (edition 2024), no file system access               |
| Backend   | `crates/app-core/src/` | Rust (edition 2024), Tauri v2                            |
| Docs site | `app/docs/`            | Rspress (separate workspace)                             |

**Prerequisites**: Node.js ≥ 24, pnpm ≥ 12, Rust ≥ 1.100.1, Tauri CLI

> Scenario logic (parsing, splitting, merging) belongs in `crates/atque`, which must not depend on Tauri or the file system. See `PLAN.md`.

## Build & Test Commands

```bash
# Install (repo root)
pnpm install

# Development — hot reload for frontend + Rust
pnpm run dev:tauri

# Frontend only
pnpm run dev

# Type-check / lint
pnpm run type-check
pnpm run check
pnpm run test

# Tauri builds
pnpm run build:tauri                     # current platform
pnpm --filter atque-ui build:tauri:mac   # macOS Universal binary (Apple Silicon + Intel)
./scripts/build-linux-docker.sh x64      # Linux via Docker (see app/docs/content/en/build-linux-docker.md)
pnpm run package:chocolatey              # Windows .nuspec
pnpm run package:homebrew               # macOS .rb formula

# Rust only
cd crates/app-core && cargo test
cd crates/app-core && cargo build --release
```

## Critical Conventions

### Skills Reference (Mandatory)

When handling tasks, always check and use relevant skills based on `skills-lock.json` before implementation.

- Prefer each skill's `SKILL.md` as the entry point.
- Use the linked `references/*.md` files when deeper details are required.
- If skill guidance conflicts with directory-level instructions (`crates/app-core/AGENTS.md`, `.github/instructions/*`), follow the narrower-scope instruction.
- Do not assume local skill directories exist in a fresh clone.
- If a required skill is missing locally, suggest opt-in setup commands:

```bash
npx skills list
npx skills add https://github.com/nodnarbnitram/claude-code-extensions --skill tauri-v2
npx skills add https://github.com/hyf0/vue-skills --skill vue-best-practices
npx skills add https://github.com/harlan-zw/vue-ecosystem-skills --skill vue-i18n-skilld
```

### Version & Config — `app.env` is the Source of Truth

All app metadata (name, version, URLs, author) lives in [app.env](app.env). When changing the version, run `scripts/sync-version.sh` (or `scripts/update-version.ps1`) — this syncs to `Cargo.toml`, `package.json`, and `tauri.conf.json`. **Never edit those files directly.**

### Rust Backend

**Adding a new command** — add to [crates/app-core/src/command.rs](crates/app-core/src/command.rs), then register in [crates/app-core/src/main.rs](crates/app-core/src/main.rs):

```rust
#[tauri::command]
async fn my_command(app: AppHandle, param: String) -> Result<String, String> {
    send_log_with_handle(&app, LogLevel::Info, "Starting my_command");
    // ...
    Ok(result)
}
```

- **Logging**: Use `send_log_with_handle(&app, LogLevel::Info, "…")` from [crates/app-core/src/lib.rs](crates/app-core/src/lib.rs). Never use `println!`.
- **Date/time**: Use `jiff` crate (not `chrono`).
- **Errors**: Add variants to `AppError` in [crates/app-core/src/error.rs](crates/app-core/src/error.rs) (thiserror-based). Tauri commands must return `Result<T, String>`.
- **Module privacy**: Keep modules private; re-export only public API via `lib.rs`.

### Frontend

**UI strings** — must be added for **both locales** (`en`, `ja`), in the component's `<i18n>` block or `app/ui/src/locales/*.yaml`. Never hard-code display text.

**Calling Tauri commands**:

```typescript
import { invoke } from '@tauri-apps/api/core';
const result = await invoke<string>('my_command', { param: 'value' });
```

**State management**:

- `ConfigStore` — theme + locale (persisted via `pinia-plugin-persistedstate`)
- `GlobalStore` — transient UI state (loading, progress, messages)

**pnpm scoping**: Always `pnpm --filter atque-ui <cmd>` for frontend-only operations.

## Key Files

| File                                                                           | Purpose                                        |
| ------------------------------------------------------------------------------ | ---------------------------------------------- |
| [crates/app-core/src/command.rs](crates/app-core/src/command.rs)               | Tauri commands — add new commands here         |
| [crates/app-core/src/main.rs](crates/app-core/src/main.rs)                     | App entry — register commands + plugins        |
| [crates/app-core/src/error.rs](crates/app-core/src/error.rs)                   | `AppError` variants                            |
| [crates/app-core/src/lib.rs](crates/app-core/src/lib.rs)                       | Public API: `send_log_with_handle`, `LogLevel` |
| [app/ui/src/components/MainContent.vue](app/ui/src/components/MainContent.vue) | Main UI component                              |
| [app.env](app.env)                                                             | App metadata & version (source of truth)       |

## Platform Build Docs

See `app/docs/content/en/` for detailed platform guides:

- [build-linux.md](app/docs/content/en/build-linux.md) / [build-linux-docker.md](app/docs/content/en/build-linux-docker.md)
- [build-macos.md](app/docs/content/en/build-macos.md)
- [build-windows.md](app/docs/content/en/build-windows.md)
- [publishing.md](app/docs/content/en/publishing.md) — Chocolatey & Homebrew packaging
