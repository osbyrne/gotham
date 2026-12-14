#!/bin/sh
set -eu
xcodebuild -quiet -project src-tauri/control/GothamControl.xcodeproj \
  -target GothamControl -configuration Release \
  SYMROOT="$PWD/target/control" OBJROOT="$PWD/target/control/obj"
