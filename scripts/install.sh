#!/bin/sh
set -eu

# Build the signed macOS Blood bundle, install into ~/Applications/Gotham Blood.app, and launch it.
direnv exec . bun run blood:build

BUNDLE="target/release/Gotham Blood.app"
DEST="$HOME/Applications/Gotham Blood.app"

pkill -x gotham-blood 2>/dev/null || true
sleep 1

rm -rf "$DEST"
cp -R "$BUNDLE" "$DEST"

# Older installers staged the previous bundle in .gotham-update.* beside DEST and
# sometimes left those staging directories behind. They are disposable.
/usr/bin/find "$HOME/Applications" -maxdepth 1 -type d -name '.gotham-update.*' -exec /bin/rm -rf {} +

open "$DEST"
