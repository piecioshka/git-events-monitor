#!/usr/bin/env bash
# Build the last commit (HEAD) as a release bundle and install it into /Applications.
# The build runs in a temporary git worktree, so uncommitted changes in the working copy
# never end up in the installed app and never break the build.
set -euo pipefail

APP_NAME="Git Events Monitor.app"
BINARY_NAME="git-events-monitor"
TARGET_DIR="/Applications"
TARGET="${TARGET_DIR}/${APP_NAME}"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WORKTREE="${ROOT}/tmp/install-worktree"
# Shared with the regular build so Cargo reuses compiled dependencies.
export CARGO_TARGET_DIR="${ROOT}/src-tauri/target"
SOURCE="${CARGO_TARGET_DIR}/release/bundle/macos/${APP_NAME}"

cleanup() {
  git -C "$ROOT" worktree remove --force "$WORKTREE" > /dev/null 2>&1 || true
}
trap cleanup EXIT

if [ ! -d "${ROOT}/node_modules" ]; then
  echo "Run npm install first" >&2
  exit 1
fi

cleanup
git -C "$ROOT" worktree prune
git -C "$ROOT" worktree add --detach "$WORKTREE" HEAD > /dev/null
ln -s "${ROOT}/node_modules" "${WORKTREE}/node_modules"
echo "Building $(git -C "$ROOT" log -1 --format='%h %s')"

# Only the .app for this Mac: the dmg is not needed here and takes disk space.
(cd "$WORKTREE" && npx tauri build --bundles app)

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
# The copy in /Applications is the one in use; Cargo's caches stay for the next build.
rm -rf "${CARGO_TARGET_DIR}/release/bundle"
echo "Installed ${APP_NAME} into ${TARGET_DIR}"
open "$TARGET"
