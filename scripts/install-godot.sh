#!/usr/bin/env bash
# Installs Godot $GODOT_VERSION (default 4.8) for Linux into /usr/local/bin,
# and with --templates also the export templates for the three desktops.
# Used by CI and the deploy workflow.
set -euo pipefail
VERSION="${GODOT_VERSION:-4.8}"
BASE="https://github.com/godotengine/godot/releases/download/${VERSION}-stable"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

if ! command -v godot >/dev/null || ! godot --version | grep -q "^${VERSION}\.stable"; then
  curl -sSfL -o "$TMP/godot.zip" "$BASE/Godot_v${VERSION}-stable_linux.x86_64.zip"
  unzip -q "$TMP/godot.zip" -d "$TMP"
  sudo install "$TMP/Godot_v${VERSION}-stable_linux.x86_64" /usr/local/bin/godot
fi

if [ "${1:-}" = "--templates" ]; then
  DEST="$HOME/.local/share/godot/export_templates/${VERSION}.stable"
  if [ -f "$DEST/macos.zip" ]; then
    echo "export templates already in $DEST"
    exit 0
  fi
  curl -sSfL -o "$TMP/t.tpz" "$BASE/Godot_v${VERSION}-stable_export_templates.tpz"
  # Only the desktop templates: the full set is 1.3 GB.
  unzip -q -o "$TMP/t.tpz" -d "$TMP" \
    templates/linux_release.x86_64 templates/linux_debug.x86_64 \
    templates/windows_release_x86_64.exe templates/windows_debug_x86_64.exe \
    templates/macos.zip templates/version.txt
  mkdir -p "$DEST"
  mv "$TMP"/templates/* "$DEST/"
  echo "export templates installed in $DEST"
fi
