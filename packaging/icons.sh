#!/usr/bin/env bash
# Regenerate every app icon file from assets/app-icon/localagenda.svg.
#
# Needs: resvg (brew install resvg / cargo install resvg). The outputs are committed, so building
# and packaging never need these tools.
#
#   packaging/icons.sh
#
# The icon is the calendar glyph on the suite night tile; edit the SVG (and the Android vectors in
# android/app/src/main/res/drawable/ic_launcher_*.xml to match), then run this script.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/assets/app-icon"
SVG="$DIR/localagenda.svg"
ID="com.localagenda.app"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

command -v resvg >/dev/null || { echo "error: resvg not found (cargo install resvg)" >&2; exit 1; }

render() {
  local src="$1" size="$2" out="$3"
  resvg -w "$size" -h "$size" "$src" "$out" </dev/null
}

render "$SVG" 1024 "$DIR/localagenda-1024.png"

# Linux hicolor theme (also the runtime window icon on Windows and Linux: 256x256).
for s in 16 24 32 48 64 128 256 512; do
  mkdir -p "$DIR/hicolor/${s}x${s}/apps"
  render "$SVG" "$s" "$DIR/hicolor/${s}x${s}/apps/$ID.png"
done
mkdir -p "$DIR/hicolor/scalable/apps"
cp "$SVG" "$DIR/hicolor/scalable/apps/$ID.svg"

# Windows .ico.
ICO_PNGS=()
for s in 16 20 24 32 40 48 64 128 256; do
  render "$SVG" "$s" "$TMP/ico-$s.png"
  ICO_PNGS+=("$TMP/ico-$s.png")
done
(cd "$ROOT" && cargo run -q -p xtask -- ico "$DIR/localagenda.ico" "${ICO_PNGS[@]}")

echo "icons written to $DIR"
