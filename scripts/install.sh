#!/bin/sh
set -eu

# Build the macOS desktop bundle, rewrite any Nix libiconv dylib to macOS system libiconv,
# ad-hoc sign, install into ~/Applications/Gotham.app, and launch it.
direnv exec . bun run desktop

BUNDLE="target/release/bundle/macos/Gotham.app"
DEST="$HOME/Applications/Gotham.app"
BIN="$DEST/Contents/MacOS/gotham-desktop"

pkill -x gotham-desktop 2>/dev/null || true
sleep 1

rm -rf "$DEST"
cp -R "$BUNDLE" "$DEST"

NIX_ICONV=$(otool -L "$BIN" | awk '/nix\/store.*libiconv\.2\.dylib/ {print $1}')
if [ -n "$NIX_ICONV" ]; then
  /usr/bin/install_name_tool -change "$NIX_ICONV" /usr/lib/libiconv.2.dylib "$BIN"
  /usr/bin/codesign --force --sign - "$BIN"
  /usr/bin/codesign --force --sign - "$DEST"
fi

open "$DEST"
