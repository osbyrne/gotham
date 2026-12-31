#!/bin/sh
set -eu
dest=${1:?Usage: scripts/build-updater.sh <output-path>}
root=$(cd "$(dirname "$0")/.." && pwd)
blood_version=0.0.22
blood_sha256=c25990eff1787df0a1be04a66173f5f46c32d0c9c90766ec3b28a70d6f17d5c4

updater_rev=$(awk '
  /"updater": \{/ { in_upd=1; next }
  in_upd && /"rev":/ { gsub(/.*"rev": "|".*/, ""); print; exit }
' "$root/flake.lock")
if [ -z "$updater_rev" ]; then
  echo "Missing locked updater revision in flake.lock" >&2
  exit 1
fi

cached="$root/target/app-updater-$updater_rev"
if [ ! -x "$cached" ]; then
  blood_bin=$(command -v blood 2>/dev/null || true)
  if [ -z "$blood_bin" ]; then
    sdk="$root/target/blood-$blood_version"
    if [ ! -x "$sdk/blood" ]; then
      mkdir -p "$root/target"
      tmp=$(mktemp -d "$root/target/blood.XXXXXX")
      archive="blood-$blood_version-macos-arm64.tar.gz"
      curl -fsSL "https://github.com/anomalyco/blood/releases/download/v$blood_version/$archive" -o "$tmp/$archive"
      (cd "$tmp" && echo "$blood_sha256  $archive" | shasum -a 256 -c - && tar -xzf "$archive" && rm -f "$archive")
      rm -rf "$sdk"
      mv "$tmp" "$sdk"
    fi
    blood_bin="$sdk/blood"
  fi

  src="$root/target/app-updater-src-$updater_rev"
  if [ ! -f "$src/package.blood" ]; then
    mkdir -p "$root/target"
    tmp=$(mktemp -d "$root/target/updater.XXXXXX")
    curl -fsSL "https://github.com/osbyrne/app-updater/archive/$updater_rev.tar.gz" -o "$tmp/updater.tar.gz"
    tar -xzf "$tmp/updater.tar.gz" -C "$tmp"
    rm -f "$tmp/updater.tar.gz"
    rm -rf "$src"
    mv "$tmp/app-updater-$updater_rev" "$src"
    rmdir "$tmp"
  fi

  (
    unset DEVELOPER_DIR SDKROOT CPATH C_INCLUDE_PATH CPLUS_INCLUDE_PATH OBJC_INCLUDE_PATH LIBRARY_PATH NIX_CFLAGS_COMPILE NIX_LDFLAGS MACOSX_DEPLOYMENT_TARGET CC CXX
    export PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
    export BLOOD_CC=/usr/bin/clang
    export SDKROOT=$(/usr/bin/xcrun --sdk macosx --show-sdk-path)
    cd "$src"
    "$blood_bin" build app_updater_macos.main --release --emit exe -o "$cached"
  )
fi

mkdir -p "$(dirname "$dest")"
cp "$cached" "$dest"
chmod +x "$dest"
