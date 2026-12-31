#!/bin/sh
# Rebuilds blood/shared (the calendar and domain logic used by mobile and the Chrome
# extension) into the WebAssembly module and its JS runtime.
set -eu
cd "$(dirname "$0")/.."
root=$PWD
version=0.0.22
if [ "$(uname -sm)" != "Darwin arm64" ]; then
  echo "The shared runtime build currently targets Apple Silicon macOS hosts." >&2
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
case "${1:-shared}" in
  shared) ;;
  test)
    (cd blood/shared && exec blood test) ;;
  *)
    echo "Usage: scripts/shared.sh [shared|test]" >&2
    exit 1
    ;;
esac
linker="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | awk '/^host:/ {print $2}')/bin/gcc-ld/wasm-ld"
export BLOOD_WASM_LD="${BLOOD_WASM_LD:-$linker}"
(cd blood/shared && blood test && BLOOD_CPU=-mno-simd128 blood build shared --target wasm32-unknown-unknown --emit cdylib -o "$root/target/shared.wasm")
bunx --package binaryen@134.0.0 wasm2js target/shared.wasm --enable-bulk-memory --enable-nontrapping-float-to-int -Oz -o target/shared.js
bun scripts/blood-runtime.mjs target/shared.js
