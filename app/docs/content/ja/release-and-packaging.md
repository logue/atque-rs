# リリースとパッケージング

## 本番ビルド

```bash
pnpm build:tauri
```

## Linuxビルド

`docker/`と`scripts/`の補助スクリプトを使って再現可能なビルドを行います。

## アプリのアイコン

元の画像は、ルートフォルダーの`logo.png`です。`crates/app-core/icons/source/`には、そこから作った画像があります。`app-icon.png`は余白を除いたもの、`app-icon-macos.png`はmacOSに合わせた余白と背景を付けたもの、`app-icon-android.png`はAndroid用の余白を付けたものです。

```bash
cd app/ui
pnpm tauri icon ../../crates/app-core/icons/source/app-icon-macos.png -o /tmp/icons-macos
pnpm tauri icon ../../crates/app-core/icons/source/icons.json -o ../../crates/app-core/icons
cp /tmp/icons-macos/icon.icns ../../crates/app-core/icons/icon.icns
```

`app/ui/public/`と`app/docs/content/public/`の`favicon.ico`には、`app-icon.png`の16、32、48ピクセルの画像が入っています。
