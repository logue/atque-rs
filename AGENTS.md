# AGENTS.md

Repository-wide rules for AI coding agents. Narrower scope wins on conflict:
`crates/app-core/AGENTS.md`, `.github/instructions/*` > `.github/copilot-instructions.md` > this file.

## Repository

- Monorepo: `crates/atque/` (core library, Rust 2024), `crates/app-core/` (Tauri v2 app), `app/ui/` (Vue 3 + Carbon Web Components, Rstack), `app/docs/` (Rspress).
- Based on [fullerene-tauri-starter](https://github.com/logue/fullerene-tauri-starter). Keep its layout and file names, so that its updates stay easy to bring in.
- Package manager: pnpm (do not use npm or yarn). Keep `minimumReleaseAge: 0` in `pnpm-workspace.yaml`. Tooling runs through Rstack (`rs`, see below).
- `app.env` is the source of truth for app name/version (`crates/app-core` and `app/ui`); sync with `pnpm --filter atque-ui sync:env` instead of editing version fields. It is committed, so no secrets; machine-specific values go in the ignored `.env`.

## Skills

Load the matching skill before working in an area (registry: `skills-lock.json`).

| Area         | Skills                                                                  |
| ------------ | ----------------------------------------------------------------------- |
| Vue          | `vue-best-practices`, `create-adaptable-composable`, `vue-debug-guides` |
| i18n / Pinia | `vue-i18n-skilld`, `vue-pinia-best-practices`                           |
| Tests        | `vue-testing-best-practices`                                            |
| Tauri / Rust | `tauri-v2`, `rust-best-practices`                                       |
| Rstack       | `rsbuild-best-practices`, `rstest-best-practices`, `rsdoctor-analysis`  |
| npm packages | `rslib-best-practices`, `rslib-modern-package`                          |

- If a skill is missing locally, suggest `pnpm run skills:install` (or `npx skills add <repo> --skill <name>`) and continue.
- Never commit skill caches (`.agents/`, `.claude/skills/`).

## Commands

| Task                    | Command                                                  |
| ----------------------- | -------------------------------------------------------- |
| Frontend dev / build    | `pnpm run dev` / `pnpm run build`                        |
| Tauri app dev / build   | `pnpm run dev:tauri` / `pnpm run build:tauri`            |
| Type check (vize, TS 7) | `pnpm run type-check`                                    |
| Lint and format         | `pnpm run lint` (fixes), `pnpm run check` (reports only) |
| Tests                   | `pnpm run test`                                          |
| Docs site               | `pnpm run dev:docs` / `pnpm run build:docs`              |
| Rust                    | `cargo check`, `cargo clippy`, `cargo test`              |

Before finishing: `pnpm run check`, `pnpm run type-check` and `pnpm run test` must pass, plus `cargo clippy` for Rust changes.
Lint and format settings live only in the root `oxc.config.ts`. When running `oxlint` or `oxfmt` directly, always pass `-c oxc.config.ts`; without it they use their defaults.

## Documentation Comments (Mandatory)

New or modified symbols need English doc comments:

- TS/JS: JSDoc on functions, constants and classes (`@param`, `@returns`, `@throws`, `@example` as applicable).
- Rust: Rustdoc on functions, constants and types (`# Arguments`, `# Returns`, `# Errors`, `# Panics`, `# Examples` as applicable).

## Product Specification

`PLAN.md` holds the design and its rationale, `PROGRESS.md` the progress. Read `PLAN.md` before working on `crates/atque`.

- Atque-rs is a Rust port of [Atque](https://codeberg.org/treellama/atque): it splits and merges Marathon / Aleph One scenarios.
- **License policy** (`PLAN.md` §2.6): the project is MIT. Never copy or translate code from Atque or Aleph One (both GPL); take only facts about the file formats.
- `crates/atque` never touches the file system and never depends on Tauri. It must also build for `wasm32-unknown-unknown`, so use pure Rust dependencies only.
- `crates/app-core` holds only the Tauri commands, file access and error reporting; the logic belongs in `crates/atque`.
- Unchanged and unknown chunks must survive a split and merge byte for byte.

## Code Design

- **Facade pattern**: keep the public API small and focused on high-level operations. Hide binary parsing, encoding and version handling.
- Prioritize the clarity of the external API over internal implementation patterns.

## Rstack

Rstack CLI (`rs`) runs Rsbuild, Rstest and Rspress from each package's `rstack.config.ts`.

- Docs: `node_modules/rstack/docs/llms.txt`, or <https://rstack.rs/llms.txt>. Run `rs -h` for CLI help.
- Import test APIs from `rstack/test` and Rsbuild helpers from `rstack/app`.
- No Tauri plugin for Rsbuild is needed; the Tauri-related options are commented in `app/ui/rstack.config.ts`.
- `server.port` there and `build.devUrl` in `crates/app-core/tauri.conf.json` must match.

## Carbon

The UI uses the official `@carbon/web-components` as custom elements. Do not add `@carbon/vue` or `@carbon/react`.

- Register components in `app/ui/src/plugins/carbon.ts`, always through their `index.js`.
- Pass booleans, numbers and objects with `.prop` (`:open.prop="open"`); strings can be plain attributes.
- Events are `cds-*` custom events, such as `@cds-modal-closed`. `v-model` works on `cds-textarea` and `cds-text-input`.
- Icons: import from `@carbon/icons/es/<name>/<size>.js` and render with `<cds-icon>`.
- Style with Carbon tokens (`var(--cds-*)` or `@carbon/styles/scss/*`), not literal colors or sizes. Shadow DOM internals can only be styled through tokens and `::part()`.

## Translation Workflow

When adding or changing UI strings (`app/ui/src/locales/`, `<i18n>` blocks) or documentation (`app/docs/content/`), use the `translation-guard` MCP server:

1. Call `get_translation_context` with the source text to get the rules and matching terms from `TRANSLATION.md`.
2. Translate by those rules. In particular, tell actions, states and results apart.
3. Keep each sentence in one key, with placeholders for values. Never assemble a sentence from several keys or by concatenation; merge such keys if you find them.
4. Before saving, run `lint_translation` and fix what it reports. It does not check the meaning.

If the server is unavailable, read `TRANSLATION.md` instead, and `translation/<locale>.md` if it exists. Add a term there when a word needs a fixed translation.

## Git & PR Rules

- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/),
  e.g. `fix(api): handle 429 rate limit with exponential backoff`.
- ~~PRs should be focused on a single purpose; aim for diffs under ~400 lines.~~
- Commits and PRs are made in the name of the human you work with (their git configuration). Do not change `user.name` / `user.email`.
- ~~**No mention of AI**: no "Co-Authored-By: Claude/Codex", no "Generated with…", no "AI-assisted" in commits, PRs or comments.~~
- ~~Minimum **1 approving review** required before merging to `main`.~~
- **Secrets and personal data**: `git diff origin/main...HEAD` contains no secret, capability URL, credential or personal path.
- **PR description must include**: what changed, how to test, and screenshots if UI is affected.
