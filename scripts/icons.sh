#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

source_png=assets/icon-source.png
menu_svg=assets/menu.svg

# Compose macOS Dock squircle app icon, full-bleed extension squircle, and transparent website favicons.
bun scripts/compose-icons.ts "$source_png" "$tmp/app.png" "$tmp/ext.png" \
  web/public/gotham.png landing/public/gotham.png

bunx tauri icon "$tmp/app.png" -o "$tmp/app"
for file in icon.icns icon.png 32x32.png 128x128.png 128x128@2x.png; do
  cp "$tmp/app/$file" src-tauri/icons/
done

bunx tauri icon "$menu_svg" -p 36 -o "$tmp/menu"
cp "$tmp/menu/36x36.png" src-tauri/icons/menu.png

bunx tauri icon "$tmp/ext.png" -p 16,32,48,128 -o extension/public/icon
