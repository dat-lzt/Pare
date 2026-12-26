#!/bin/bash
# Create macOS DMG using hdiutil (no Finder Automation permission required).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TAURI_DIR="$ROOT/apps/desktop/src-tauri"
CONF="$TAURI_DIR/tauri.conf.json"

TARGET_ARG="${1:-}"
if [[ -n "$TARGET_ARG" ]]; then
  BUNDLE_ROOT="$TAURI_DIR/target/$TARGET_ARG/release/bundle"
else
  BUNDLE_ROOT="$TAURI_DIR/target/release/bundle"
fi

APP_DIR="$BUNDLE_ROOT/macos"
OUT_DIR="$BUNDLE_ROOT/dmg"

NAME="$(python3 -c "import json; print(json.load(open('$CONF'))['productName'])")"
VERSION="$(python3 -c "import json; print(json.load(open('$CONF'))['version'])")"

if [[ -n "$TARGET_ARG" ]]; then
  case "$TARGET_ARG" in
    aarch64-*) ARCH="aarch64" ;;
    x86_64-*) ARCH="x64" ;;
    *) ARCH="$TARGET_ARG" ;;
  esac
else
  case "$(uname -m)" in
    arm64) ARCH="aarch64" ;;
    x86_64) ARCH="x64" ;;
    *) ARCH="$(uname -m)" ;;
  esac
fi

APP="$APP_DIR/$NAME.app"
DMG="$OUT_DIR/${NAME}_${VERSION}_${ARCH}.dmg"

if [[ ! -d "$APP" ]]; then
  echo "App bundle not found: $APP" >&2
  exit 1
fi

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/pare-dmg.XXXXXX")"
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT

mkdir -p "$OUT_DIR" "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "$NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
echo "Created DMG: $DMG"
