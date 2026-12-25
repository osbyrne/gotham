#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

source_png=assets/icon-source.png
menu_svg=assets/menu.svg

# Compose macOS Dock squircle app icon, full-bleed extension squircle, and transparent landing favicon.
bun scripts/compose-icons.ts "$source_png" "$tmp/app.png" "$tmp/ext.png" \
  landing/public/gotham.png

iconset="$tmp/Gotham.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$tmp/app.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$tmp/app.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o assets/icon.icns

mkdir -p extension/public/icon
for size in 16 32 48 128; do
  sips -z "$size" "$size" "$tmp/ext.png" --out "extension/public/icon/${size}x${size}.png" >/dev/null
done

if command -v rsvg-convert >/dev/null 2>&1; then
  rsvg-convert -w 36 -h 36 "$menu_svg" -o assets/menu.png
elif command -v qlmanage >/dev/null 2>&1; then
  qlmanage -t -s 36 -o "$tmp" "$menu_svg" >/dev/null 2>&1
  if [ -f "$tmp/menu.svg.png" ]; then
    cp "$tmp/menu.svg.png" assets/menu.png
  fi
fi
