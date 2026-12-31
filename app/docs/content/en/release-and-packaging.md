# Release and Packaging

## Production build

```bash
pnpm build:tauri
```

## Linux builds

Use helper scripts in `scripts/` with Docker files in `docker/` for reproducible builds.

## App icon

`logo.png` in the root folder is the original. The sources in `crates/app-core/icons/source/` are made from it: `app-icon.png` without the empty border, `app-icon-macos.png` on a plate with the margins that macOS expects, and `app-icon-android.png` with the margins for adaptive icons.

```bash
cd app/ui
pnpm tauri icon ../../crates/app-core/icons/source/app-icon-macos.png -o /tmp/icons-macos
pnpm tauri icon ../../crates/app-core/icons/source/icons.json -o ../../crates/app-core/icons
cp /tmp/icons-macos/icon.icns ../../crates/app-core/icons/icon.icns
```

The `favicon.ico` files in `app/ui/public/` and `app/docs/content/public/` have the sizes 16, 32 and 48 of `app-icon.png`.
