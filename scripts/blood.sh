#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
root=$PWD
version=0.0.22
if [ "$(uname -sm)" != "Darwin arm64" ]; then
  echo "The Blood desktop build currently targets Apple Silicon macOS." >&2
  exit 1
fi
sdk="$root/target/blood-$version"
if [ ! -x "$sdk/blood" ]; then
  mkdir -p target
  tmp=$(mktemp -d "$root/target/blood.XXXXXX")
  archive="blood-$version-macos-arm64.tar.gz"
  curl -fsSL "https://github.com/anomalyco/blood/releases/download/v$version/$archive" -o "$tmp/$archive"
  (cd "$tmp" && echo "c25990eff1787df0a1be04a66173f5f46c32d0c9c90766ec3b28a70d6f17d5c4  $archive" | shasum -a 256 -c - && tar -xzf "$archive" && unlink "$archive")
  rm -rf "$sdk"
  mv "$tmp" "$sdk"
fi
export PATH="$sdk:$PATH"
export BLOOD_CC=/usr/bin/clang
export SDKROOT=$(/usr/bin/xcrun --sdk macosx --show-sdk-path)
if [ -f "$root/blood/desktop/package.lock" ]; then
  (cd "$root/blood/desktop" && blood pkg fetch)
fi
case "${1:-run}" in
  test)
    (cd blood/shared && blood test)
    cd blood/desktop
    exec blood test ;;
  shared)
    linker="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | awk '/^host:/ {print $2}')/bin/gcc-ld/wasm-ld"
    export BLOOD_WASM_LD="${BLOOD_WASM_LD:-$linker}"
    (cd blood/shared && blood test && BLOOD_CPU=-mno-simd128 blood build shared --target wasm32-unknown-unknown --emit cdylib -o "$root/target/shared.wasm")
    bunx --package binaryen@134.0.0 wasm2js target/shared.wasm --enable-bulk-memory --enable-nontrapping-float-to-int -Oz -o target/shared.js
    bun scripts/blood-runtime.mjs target/shared.js
    exit 0 ;;
  build|run) ;;
  *) echo "Usage: scripts/blood.sh [build|run|test|shared]" >&2; exit 1 ;;
esac
cargo build --locked --release --bin gotham
app="$root/target/release/Gotham Blood.app"
bin="$app/Contents/MacOS"
mkdir -p "$bin" "$app/Contents/Resources"
cp blood/desktop/Info.plist "$app/Contents/"
cp assets/icon.icns assets/menu.png update-ed25519.pub "$app/Contents/Resources/"
cp target/release/gotham "$bin/gotham"
(cd blood/desktop && blood build -o "$bin/gotham-blood")
sh "$root/scripts/build-updater.sh" "$bin/app-updater"
for exe in "$bin/gotham" "$bin/gotham-blood" "$bin/app-updater"; do
  iconv=$(otool -L "$exe" | awk '/nix\/store.*libiconv\.2\.dylib/ {print $1}')
  if [ -n "$iconv" ]; then
    install_name_tool -change "$iconv" /usr/lib/libiconv.2.dylib "$exe"
  fi
  codesign --force --sign - "$exe"
done
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
if [ "${1:-run}" = run ]; then
  exec "$bin/gotham-blood"
fi
