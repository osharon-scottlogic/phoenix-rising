#!/usr/bin/env bash
# Downloads the webrtc-native GDExtension into godot/addons/webrtc. Godot's
# desktop builds need it for WebRTC (RENDEZVOUS.md section 6). The full
# release is ~130 MB, so it isn't committed: only the libraries for the
# platforms we ship (Windows x86_64, macOS universal, Linux x86_64) are kept.
set -euo pipefail
VERSION="${WEBRTC_NATIVE_VERSION:-1.1.0-stable}"
DEST="$(cd "$(dirname "$0")/.." && pwd)/godot/addons/webrtc"
STAMP="$DEST/.version"

if [ -f "$STAMP" ] && [ "$(cat "$STAMP")" = "$VERSION" ]; then
  echo "webrtc-native $VERSION already in $DEST"
  exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -sSfL -o "$TMP/webrtc.zip" \
  "https://github.com/godotengine/webrtc-native/releases/download/${VERSION}/godot-extension-webrtc.zip"
unzip -q "$TMP/webrtc.zip" -d "$TMP"

rm -rf "$DEST"
mkdir -p "$DEST/lib"
cp "$TMP"/webrtc/LICENSE.* "$DEST/"
for lib in \
  libwebrtc_native.linux.template_debug.x86_64.so \
  libwebrtc_native.linux.template_release.x86_64.so \
  libwebrtc_native.windows.template_debug.x86_64.dll \
  libwebrtc_native.windows.template_release.x86_64.dll \
  libwebrtc_native.macos.template_debug.universal.framework \
  libwebrtc_native.macos.template_release.universal.framework; do
  cp -R "$TMP/webrtc/lib/$lib" "$DEST/lib/"
done
cat > "$DEST/webrtc.gdextension" <<'GDEXT'
[configuration]

entry_symbol = "webrtc_extension_init"
compatibility_minimum = 4.1

[libraries]

linux.debug.x86_64 = "lib/libwebrtc_native.linux.template_debug.x86_64.so"
linux.release.x86_64 = "lib/libwebrtc_native.linux.template_release.x86_64.so"
windows.debug.x86_64 = "lib/libwebrtc_native.windows.template_debug.x86_64.dll"
windows.release.x86_64 = "lib/libwebrtc_native.windows.template_release.x86_64.dll"
macos.debug = "lib/libwebrtc_native.macos.template_debug.universal.framework"
macos.release = "lib/libwebrtc_native.macos.template_release.universal.framework"
GDEXT
echo "$VERSION" > "$STAMP"
echo "webrtc-native $VERSION installed in $DEST"
