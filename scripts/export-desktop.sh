#!/usr/bin/env bash
# Exports the game and the arena app for Windows, macOS and Linux
# (ARCHITECTURE.md section 12) and zips each one into build/dist/ under a
# fixed name, so "releases/latest/download/<name>" links always work.
# Needs godot, its export templates and the WebRTC extension
# (scripts/fetch-webrtc.sh). Exits non-zero if any export fails.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GODOT="${GODOT:-godot}"
BUILD="$ROOT/build"
DIST="$BUILD/dist"
rm -rf "$BUILD"
mkdir -p "$DIST"

export_one() {
  local preset="$1" app="$2" os="$3"
  echo "== $preset"
  local log="$BUILD/$app-$os.log"
  mkdir -p "$BUILD/$app-$os"
  "$GODOT" --headless --path "$ROOT/godot" --export-release "$preset" 2>&1 | tee "$log"
  # Godot can exit 0 after a failed export, so check the log and the output.
  if grep -qE "ERROR: .*(export|Export)|SCRIPT ERROR|Parse Error" "$log"; then
    echo "export of $preset reported errors" >&2
    return 1
  fi
  if [ "$os" = macos ]; then
    [ -s "$BUILD/$app-macos.zip" ] || { echo "no output for $preset" >&2; return 1; }
    mv "$BUILD/$app-macos.zip" "$DIST/$app-macos.zip"
    rmdir "$BUILD/$app-$os"
  else
    [ -n "$(ls -A "$BUILD/$app-$os")" ] || { echo "no output for $preset" >&2; return 1; }
    (cd "$BUILD" && zip -qry "$DIST/$app-$os.zip" "$app-$os")
  fi
}

for app in PhoenixRising PhoenixRisingArena; do
  label=""
  [ "$app" = PhoenixRisingArena ] && label="Arena "
  export_one "${label}Windows" "$app" windows
  export_one "${label}macOS" "$app" macos
  export_one "${label}Linux" "$app" linux
done
ls -la "$DIST"
