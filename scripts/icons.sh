#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
source_svg=web/public/gotham.svg
# Leave space around the tile on the Dock. Use only its outline in the menu bar.
sed 's/viewBox="0 0 32 32"/viewBox="-4 -4 40 40"/' "$source_svg" > "$tmp/app.svg"
sed '/<rect/d;s/#fff/#000/;s/viewBox="0 0 32 32"/viewBox="4 4 24 24"/' "$source_svg" > "$tmp/menu.svg"
bunx tauri icon "$tmp/app.svg" -o "$tmp/app"
for file in icon.icns icon.png 32x32.png 128x128.png 128x128@2x.png; do
  cp "$tmp/app/$file" src-tauri/icons/
done
bunx tauri icon "$tmp/menu.svg" -p 36 -o "$tmp/menu"
cp "$tmp/menu/36x36.png" src-tauri/icons/menu.png
bunx tauri icon "$source_svg" -p 16,32,48,128 -o extension/public/icon
