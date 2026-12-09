#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
mkdir "$temporary/Haven.iconset"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    pixels=$((size * scale))
    suffix=
    if [ "$scale" -eq 2 ]; then suffix=@2x; fi
    magick -background none assets/HavenIcon.svg -resize "${pixels}x${pixels}" "PNG32:$temporary/Haven.iconset/icon_${size}x${size}${suffix}.png"
  done
done
iconutil -c icns "$temporary/Haven.iconset" -o assets/Haven.icns
sips -g format assets/Haven.icns
