#!/usr/bin/env bash
# Build the release bundle and install it into /Applications.
set -euo pipefail

APP_NAME="Git Events Monitor.app"
BINARY_NAME="git-events-monitor"
SOURCE="src-tauri/target/release/bundle/macos/${APP_NAME}"
TARGET_DIR="/Applications"
TARGET="${TARGET_DIR}/${APP_NAME}"

cd "$(dirname "$0")/.."

# CI=true skips the Finder AppleScript step of the dmg bundler, which hangs without a GUI session.
CI=true npm run build

if [ ! -d "$SOURCE" ]; then
  echo "Bundle not found: $SOURCE" >&2
  exit 1
fi

# Stop the installed instance so the bundle can be replaced.
if pgrep -x "$BINARY_NAME" > /dev/null; then
  echo "Stopping running ${APP_NAME}"
  pkill -x "$BINARY_NAME" || true
  for _ in $(seq 1 20); do
    pgrep -x "$BINARY_NAME" > /dev/null || break
    sleep 0.25
  done
fi

rm -rf "$TARGET"
ditto "$SOURCE" "$TARGET"
echo "Installed ${APP_NAME} into ${TARGET_DIR}"
echo "Start it with: open \"${TARGET}\""
