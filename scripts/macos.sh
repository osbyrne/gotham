#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
root=$PWD

if [ "$(uname -sm)" != "Darwin arm64" ]; then
  echo "The SwiftUI macOS desktop build currently targets Apple Silicon macOS (macOS 26+)." >&2
  exit 1
fi

case "${1:-run}" in
  test)
    cd macos
    exec swift test
    ;;
  build|run) ;;
  *)
    echo "Usage: scripts/macos.sh [build|run|test]" >&2
    exit 1
    ;;
esac

if [ -z "${CARGO_BIN:-}" ]; then
  if command -v forge >/dev/null 2>&1; then
    CARGO_BIN=forge
  elif [ -x "$HOME/.forge/bin/forge" ]; then
    CARGO_BIN="$HOME/.forge/bin/forge"
  else
    CARGO_BIN=cargo
  fi
fi

"$CARGO_BIN" build --locked --release --bin gotham
(cd macos && swift build -c release)

app="$root/target/release/Gotham.app"
bin="$app/Contents/MacOS"
rm -rf "$app"
mkdir -p "$bin" "$app/Contents/Resources"
cp macos/Info.plist "$app/Contents/Info.plist"
cp assets/icon.icns assets/menu.png update-ed25519.pub "$app/Contents/Resources/"
cp target/release/gotham "$bin/gotham"
cp macos/.build/release/gotham-macos "$bin/gotham-macos"
sh "$root/scripts/build-updater.sh" "$bin/app-updater"

for exe in "$bin/gotham" "$bin/gotham-macos" "$bin/app-updater"; do
  iconv=$(otool -L "$exe" | awk '/nix\/store.*libiconv\.2\.dylib/ {print $1}')
  if [ -n "$iconv" ]; then
    install_name_tool -change "$iconv" /usr/lib/libiconv.2.dylib "$exe"
  fi
  codesign --force --sign - "$exe"
done
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"

if [ "${1:-run}" = run ]; then
  exec "$bin/gotham-macos"
fi
