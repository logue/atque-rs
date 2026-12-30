#!/usr/bin/env bash
# Update version across package.json, tauri.conf.json, and Cargo.toml from app.env

set -e

ENV_PATH="${1:-app.env}"

echo "📖 Reading version from .env..."

# Read version from app.env
if [[ ! -f "$ENV_PATH" ]]; then
    echo "❌ Error: app.env file not found at $ENV_PATH"
    exit 1
fi

VERSION=$(grep "^VERSION=" "$ENV_PATH" | cut -d'=' -f2 | tr -d ' \r\n')
APP_IDENTIFIER=$(grep "^APP_IDENTIFIER=" "$ENV_PATH" | cut -d'=' -f2 | tr -d ' \r\n')

if [[ -z "$VERSION" ]]; then
    echo "❌ Error: VERSION not found in app.env"
    exit 1
fi

echo "✅ Found version: $VERSION"
[[ -n "$APP_IDENTIFIER" ]] && echo "✅ Found identifier: $APP_IDENTIFIER"

# Update app/ui/package.json
echo "📝 Updating app/ui/package.json..."
PACKAGE_JSON_PATH="app/ui/package.json"
if [[ -f "$PACKAGE_JSON_PATH" ]]; then
    # Use jq if available, otherwise use sed
    if command -v jq &> /dev/null; then
        jq --arg version "$VERSION" '.version = $version' "$PACKAGE_JSON_PATH" > "${PACKAGE_JSON_PATH}.tmp"
        mv "${PACKAGE_JSON_PATH}.tmp" "$PACKAGE_JSON_PATH"
    else
        sed -i.bak -E "s/\"version\": \"[^\"]+\"/\"version\": \"$VERSION\"/" "$PACKAGE_JSON_PATH"
        rm -f "${PACKAGE_JSON_PATH}.bak"
    fi
    echo "✓ Updated app/ui/package.json to version $VERSION"
else
    echo "⚠️  Warning: $PACKAGE_JSON_PATH not found"
fi

# Update crates/app-core/tauri.conf.json
echo "📝 Updating crates/app-core/tauri.conf.json..."
TAURI_CONF_PATH="crates/app-core/tauri.conf.json"
if [[ -f "$TAURI_CONF_PATH" ]]; then
    # Use jq if available, otherwise use sed
    if command -v jq &> /dev/null; then
        jq_filter='.version = $version'
        [[ -n "$APP_IDENTIFIER" ]] && jq_filter="$jq_filter | .identifier = \$identifier"
        jq --arg version "$VERSION" --arg identifier "$APP_IDENTIFIER" "$jq_filter" "$TAURI_CONF_PATH" > "${TAURI_CONF_PATH}.tmp"
        mv "${TAURI_CONF_PATH}.tmp" "$TAURI_CONF_PATH"
    else
        sed -i.bak -E "s/\"version\": \"[^\"]+\"/\"version\": \"$VERSION\"/" "$TAURI_CONF_PATH"
        rm -f "${TAURI_CONF_PATH}.bak"
        if [[ -n "$APP_IDENTIFIER" ]]; then
            sed -i.bak -E "s/\"identifier\": \"[^\"]+\"/\"identifier\": \"$APP_IDENTIFIER\"/" "$TAURI_CONF_PATH"
            rm -f "${TAURI_CONF_PATH}.bak"
        fi
    fi
    echo "✓ Updated crates/app-core/tauri.conf.json to version $VERSION"
    [[ -n "$APP_IDENTIFIER" ]] && echo "✓ Updated crates/app-core/tauri.conf.json identifier to $APP_IDENTIFIER"
else
    echo "⚠️  Warning: $TAURI_CONF_PATH not found"
fi

# Update crates/app-core/Cargo.toml
echo "📝 Updating crates/app-core/Cargo.toml..."
CARGO_TOML_PATH="crates/app-core/Cargo.toml"
if [[ -f "$CARGO_TOML_PATH" ]]; then
    sed -i.bak -E "s/^version = \"[^\"]+\"/version = \"$VERSION\"/" "$CARGO_TOML_PATH"
    rm -f "${CARGO_TOML_PATH}.bak"
    echo "✓ Updated crates/app-core/Cargo.toml to version $VERSION"
else
    echo "⚠️  Warning: $CARGO_TOML_PATH not found"
fi

echo ""
echo "🎉 Version update complete! All files now use version $VERSION"
