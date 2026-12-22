#!/bin/sh
set -eu
# Run xcodebuild without Nix toolchain variables (LD/CC/SDKROOT/NIX_*) that break Apple ld.
env -i \
  HOME="$HOME" \
  USER="${USER:-}" \
  TMPDIR="${TMPDIR:-/tmp}" \
  PATH="/usr/bin:/bin:/usr/sbin:/sbin" \
  /usr/bin/xcodebuild -quiet -project src-tauri/control/GothamControl.xcodeproj \
  -target GothamControl -configuration Release \
  SYMROOT="$PWD/target/control" OBJROOT="$PWD/target/control/obj"
